# syntax=docker/dockerfile:1
# One build for testing and shipping (0.9.7, the owner): the tests run in the very stage the shipped binary is built in
# (`--target test`), the test server runs on that binary (`--target binary -o type=local,dest=<dir>`), and the image
# (the default target) copies it as built, from BuildKit's cache: nothing is compiled twice for one commit. The tools are
# pinned (tag and digest), so a commit builds the same web and the same binary every time. `CARGO_BUILD_JOBS` limits
# the compile on a machine short of memory (`--build-arg CARGO_BUILD_JOBS=1`); unset, every core.
FROM node:24.22.1-alpine@sha256:06d7adf3e0ef61a13f1d28682726366f97a15aa1888c934d3ecec86c33918b53 AS web
WORKDIR /app/web
RUN corepack enable
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
# The release the page's build.json names (decision 0085), as vite.config.ts reads it: ../VERSION.
COPY VERSION /app/VERSION
RUN pnpm build

# The source and its toolchain, which the release build and the tests each start from (a test run no longer waits
# for the release build, which only the image needs).
FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS source
# cmake: libopus is built from its bundled source (the downloads' smaller copies, decision 0033).
RUN apk add --no-cache musl-dev build-base cmake
# The page's target, for the test stage. Here and not there, as `COPY server/` below would fetch it again at every commit.
RUN rustup target add wasm32-unknown-unknown
# Clippy, which holds the server's functions to its complexity rules (the complexity stages): the pinned toolchain's own.
RUN rustup component add clippy
# sccache (the owner, 2026-11-21): compiles keyed on their content, not their files' times, so `$FRESH` below keeps its
# guard while the server's own crates that did not change are taken from the cache. Local disk only (no backend features).
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry cargo install --locked --no-default-features --version 0.8.2 sccache
# cargo-nextest, the one test runner (0.19): its release's own binary, pinned and checked against its digest as the images
# are; the test and e2e stages run it, with server/.config/nextest.toml.
ADD --checksum=sha256:521c5f790ed07ee69d0a88403d9d86a8c8ab27977f12fc73f22aa4e7e14a0f71 https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.152/cargo-nextest-0.9.152-x86_64-unknown-linux-musl.tar.gz /tmp/nextest.tar.gz
RUN tar -xzf /tmp/nextest.tar.gz -C /usr/local/cargo/bin && rm /tmp/nextest.tar.gz
# cargo-deny and cargo-hack (0.19, the gaps modern practice names): the dependencies checked against server/deny.toml, and
# each package checked on its own. Their releases' binaries, pinned and digest-checked as nextest's.
ADD --checksum=sha256:f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz /tmp/deny.tar.gz
RUN tar -xzf /tmp/deny.tar.gz -C /usr/local/cargo/bin --strip-components=1 cargo-deny-0.22.3-x86_64-unknown-linux-musl/cargo-deny && rm /tmp/deny.tar.gz
ADD --checksum=sha256:9381f6449ed0d331e1089aed2a171a16368631b4c91340f3426b0e648bfd0892 https://github.com/taiki-e/cargo-hack/releases/download/v0.6.47/cargo-hack-x86_64-unknown-linux-musl.tar.gz /tmp/hack.tar.gz
RUN tar -xzf /tmp/hack.tar.gz -C /usr/local/cargo/bin && rm /tmp/hack.tar.gz
ARG CARGO_BUILD_JOBS
WORKDIR /app
COPY server/ server/
# The rules crate compiles shared/genres.json in (the 26 genres, 0.18's GEN), so every stage that builds needs it.
COPY shared/ shared/
# A vendored dependency (vendor/*/VENDORED.md), beside server/ so that it is no member of its workspace.
COPY vendor/ vendor/
# The server bundles its release's What's New page (UC02): those pages alone, so the rest of the docs never rebuild it.
COPY docs/whats-new-*.md docs/
WORKDIR /app/server
# The same build settings in every stage that compiles the server's own crates (tests, e2e): a stage that differs
# compiles them again (0.13: the e2e stage rebuilt them for 15 minutes beside the tests'). Release is not incremental.
ENV CARGO_INCREMENTAL=0
# SCCACHE_IDLE_TIMEOUT=0 (2026-11-21, an A/B on a laptop): the server idled out during the long link, so --show-stats read 0.
ENV RUSTC_WRAPPER=sccache SCCACHE_DIR=/sccache SCCACHE_IDLE_TIMEOUT=0
# Every compile starts by giving the sources the time now (2026-11-02). All builds share one target cache, and COPY
# keeps the times the files had (a git archive's: the commit's), so a source older than the last build's artifacts (a
# branch built before another, built again) was judged unchanged and the other branch's binary was tested or shipped.
# Only a step whose files changed runs at all (BuildKit keeps the rest), so this costs a compile of the server's own
# crates, never the crates it uses.
ENV FRESH="find /app -path /app/server/target -prune -o -path /app/web -prune -o -type f -exec touch {} +"

FROM source AS build
# The crates and what was compiled before are kept between builds (BuildKit caches): only what changed is built again.
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && cargo build --release --locked && cp target/release/cratarr-server /cratarr-server && sccache --show-stats

# The tests, in the build's own toolchain and cache (the shipped binary's libc and allocator: musl's), from the repository's
# files they read: the shared examples the web is held to too (../web/tests/fixtures); the page's sources (a setting gone
# from the server is read nowhere on the page either, AL02.6); the Dockerfile (the image's entrypoint and health check, W4;
# the runner's stages); the pinned toolchain (rust_pin.rs); and the gate's own files (gate.rs).
FROM source AS proof
# The gate's builds at a job limit (the owner, by question, after every core hung a machine's WSL): an ARG is its own
# stage's, so the source stage's never reached here. scripts/gate.sh passes GATE_JOBS; 8 unless it names another.
ARG CARGO_BUILD_JOBS=8
ENV CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS
# Test builds with line tables only, not full debug info (the dev cycle's audit, theme 7: a test build took 4 m 02 s with it
# against 2 m 07 s without). A panic's backtrace keeps its files and lines; a debugger's variables are a local build's.
ENV CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only
# git: the server tests' cargo-deny fetches the advisory database with it (as the deny stage).
RUN apk add --no-cache git
COPY web/tests/fixtures /app/web/tests/fixtures
COPY web/src /app/web/src
COPY shared /app/shared
COPY Dockerfile /app/Dockerfile
COPY rust-toolchain.toml /app/rust-toolchain.toml
COPY scripts/server-tests.sh scripts/gate.sh /app/scripts/
COPY scripts/gate /app/scripts/gate
# The release's sums step and its workflow (release_sums.rs runs the one against a stand-in for gh and reads the other).
COPY scripts/release-sums.sh /app/scripts/release-sums.sh
COPY .github/workflows/release.yml /app/.github/workflows/release.yml
# CI's workflow, which supply_chain.rs reads for its deny job (the gate's first full run, 2026-12-07: missing here).
COPY .github/workflows/ci.yml /app/.github/workflows/ci.yml
COPY web/eslint.config.js web/eslint-suppressions.json /app/web/
COPY android/detekt.yml android/detekt-baseline.xml /app/android/
# The Android app's sources, which player_copies.rs scans for copies of the player's rules beside the page's (the gate's first
# full run, 2026-12-07: missing here).
COPY android/app/src/main /app/android/app/src/main
# What the domain's gate and crate-edge tests read (0.20's first landing gate, 2026-12-10: missing here, and read as empty,
# so one test's "does not name" passed on no file at all): the contributing guide, the spec's tiers (OWN-1), the edges' list,
# the browser suite's script, its contract check and the generated step's script.
COPY CONTRIBUTING.md crate-edges.txt /app/
COPY docs/reference/spec/server.md /app/docs/reference/spec/server.md
COPY scripts/browser-e2e.sh scripts/generated.sh /app/scripts/
COPY web/e2e/contract.check.mjs /app/web/e2e/contract.check.mjs

# Every server test (scripts/server-tests.sh all: the list and why each step is there), unoptimised (the owner, 2026-10-26:
# the tests are their own compile whatever is done, and this one is the quicker). Each step runs whatever the one before
# answered, its report kept in /report (each step's status and seconds, each nextest run's JUnit report, the list's status),
# so this stage itself passes: `docker build --target test-report -o type=local,dest=<dir> .` takes the report out (the
# gate's full tier), and the test stage fails on its status.
FROM proof AS test-run
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && mkdir /report && { REPORT=/report sh /app/scripts/server-tests.sh all; echo $? >/report/status; } && sccache --show-stats

FROM scratch AS test-report
COPY --from=test-run /report /

# The tests' answer: `docker build --target test .` fails when any step did, its steps' lines shown.
FROM test-run AS test
RUN cat /report/steps && test "$(cat /report/status)" = 0

# The pure core's tests alone (0.19, decision 0114: the gate's fast tier), the rules crate's and the domain's: seconds once
# compiled, `docker build --target pure .`.
FROM proof AS pure
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && sh /app/scripts/server-tests.sh pure

# What a range of commits brings, read three ways, each a step of the gate (the owner, 2026-12-26): secrets, the commits' form, and
# what is private. The history is the gate's `repo` build context (the repository's git directory, bind-mounted, never copied);
# HISTORY_RANGE the commits, HISTORY_NONCE, new each run, so a changed history or list never passes on a cached answer. Built by the
# gate alone: without the repo context none builds.
#
# Secrets (scripts/secrets-gate.sh), by gitleaks: its release's binary, pinned and digest-checked as nextest's. Nothing is compiled.
FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS secrets
RUN apk add --no-cache git
ADD --checksum=sha256:551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz /tmp/gitleaks.tar.gz
RUN tar -xzf /tmp/gitleaks.tar.gz -C /usr/local/bin gitleaks && rm /tmp/gitleaks.tar.gz && git config --global --add safe.directory '*'
COPY scripts/secrets-gate.sh /app/scripts/
# What it looks for, and its known false positives by fingerprint (invented test values).
COPY .gitleaks.toml .gitleaksignore /app/
ARG HISTORY_RANGE
ARG HISTORY_NONCE
RUN --mount=type=bind,from=repo,target=/repo.git echo "secrets $HISTORY_NONCE" && GIT_DIR=/repo.git GIT_WORK_TREE=/app sh /app/scripts/secrets-gate.sh "$HISTORY_RANGE"

# The commit rules (cratarr-privacy --commits, server/crates/privacy/README.md): a message's form, the test that comes with a change, a
# release note. COMMITS_OURS=--ours where the machine is the project's, which asks for the note too.
FROM proof AS commits
# The rules' starts, the findings kept on commits that landed before their rule (scripts/privacy-known), and how git heads a Rust
# hunk, by its function (.gitattributes): what the rules know the test a Red changed by.
COPY scripts/privacy-baseline scripts/privacy-known /app/scripts/
COPY .gitattributes /app/
ARG HISTORY_RANGE
ARG HISTORY_NONCE
ARG COMMITS_OURS=
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     --mount=type=bind,from=repo,target=/repo.git     sh -c "$FRESH" && cargo build --locked -p cratarr-privacy && echo "commits $HISTORY_NONCE" && git config --global --add safe.directory '*' && GIT_DIR=/repo.git GIT_WORK_TREE=/app /app/server/target/debug/cratarr-privacy --commits $COMMITS_OURS "$HISTORY_RANGE"

# What is private (scripts/privacy-gate.sh): names, identities, attribution. The list, the mailmap and the authors' emails are
# BuildKit secrets, never a layer's file; without them it fails (no check made): the gate builds it only where they are.
FROM proof AS privacy
COPY scripts/privacy-baseline scripts/privacy-known scripts/privacy-gate.sh /app/scripts/
ARG HISTORY_RANGE
ARG HISTORY_NONCE
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     --mount=type=bind,from=repo,target=/repo.git     --mount=type=secret,id=privacy-list     --mount=type=secret,id=privacy-mailmap     --mount=type=secret,id=privacy-by-hand     --mount=type=secret,id=privacy-outside     sh -c "$FRESH" && cargo build --locked -p cratarr-privacy && echo "check $HISTORY_NONCE" && GIT_DIR=/repo.git GIT_WORK_TREE=/app sh /app/scripts/privacy-gate.sh "$HISTORY_RANGE" /app/server/target/debug/cratarr-privacy

# A tree's red run (scripts/gate.sh's red step, decision 0114): the tests every Red-Test value of the range needs from that
# tree, as nextest's arguments (RED_ARGS: its packages and filters, scripts/gate/red.mjs), ignored tests too; its output,
# status and JUnit report taken out for the gate to judge each value from (no report: nothing built; a stale one from the
# shared target is removed first). The gate builds it once a tree, with the tip's Dockerfile.
FROM proof AS red-run
ARG RED_ARGS
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && mkdir /report && rm -f target/nextest/ci/junit.xml && { cargo nextest run --profile ci --locked --no-fail-fast --run-ignored all $RED_ARGS >/report/red.log 2>&1; echo $? >/report/status; } && { cp target/nextest/ci/junit.xml /report/ 2>/dev/null || true; }

FROM scratch AS red-report
COPY --from=red-run /report /

# The generated files (0.20, the gate by steps): what scripts/generated.sh writes, made here from the commit's own sources and
# taken out, so no folder of the machine is mounted. The page's types: ts-rs's export_bindings tests, on cargo test, not
# nextest (ts-rs keeps the types it wrote per process, and nextest gives each test its own), into a fresh folder; the
# environment's export folder outranks server/.cargo/config.toml's scratch one.
# From the proof stage: it compiles every test target for the bindings, so it reads every file the tests include (the page's
# conditions fixture, the Dockerfile, ...), which the proof stage holds in one place (0.20's landing gates 1 and 3,
# 2026-12-10: a file missing here, one at a time). Its job limit is the proof stage's.
FROM proof AS generated-types
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-sccache,target=/sccache     --mount=type=cache,id=cratarr-target,target=/app/server/target     sh -c "$FRESH" && mkdir -p /made/types && TS_RS_EXPORT_DIR=/made/types cargo test --locked --workspace --quiet export_bindings >/dev/null

# The rules bridge's Kotlin, from the built library's metadata (UniFFI's library mode, as scripts/rules-android.sh makes it for
# the app): a host build of server/rules-ffi, linked to musl's shared C library, as a cdylib needs (musl's default links
# statically). Its own target folder, as its flags differ from every other stage's.
FROM source AS generated-bridge
WORKDIR /app/server/rules-ffi
ENV CARGO_TARGET_DIR=/tmp/t RUSTFLAGS="-C target-feature=-crt-static"
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-sccache,target=/sccache     --mount=type=cache,id=cratarr-bridge-target,target=/tmp/t     sh -c "$FRESH" && cargo build --locked -q --lib && cargo run --locked -q --bin uniffi-bindgen -- generate --library /tmp/t/debug/libcratarr_rules_ffi.so --language kotlin --no-format --out-dir /tmp/kotlin && mkdir -p /made/bridge && cp /tmp/kotlin/app/cratarr/rules/cratarr_rules_ffi.kt /made/bridge/

# Mutation testing on the pure core (0.20, decision 0114): cargo-mutants, one version, built once on the pinned toolchain
# and kept apart from the commit's files, so no commit builds it again.
FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS mutants-tool
RUN apk add --no-cache musl-dev
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry cargo install --locked --version 27.1.0 cargo-mutants --root /mutants

# The rules' and the domain's code changed one way at a time, each change tested with nextest: one slice of them a week
# (MUTANTS_SHARDS, the gate's mutants step), its shards side by side in their own copies of the tree
# (scripts/gate/mutants-run.sh). The misses, the mutants tested, the log and the status taken out (mutants-report) for the
# gate's weekly mutants step (0: every mutant caught; 2: some missed; 3: some timed out; 4: the tests fail unmutated).
FROM proof AS mutants-run
COPY --from=mutants-tool /mutants/bin/cargo-mutants /usr/local/cargo/bin/cargo-mutants
ARG MUTANTS_SHARDS=0/1
ARG MUTANTS_ARGS=
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-sccache,target=/sccache     --mount=type=bind,from=mutantsdiff,target=/diff     sh -c "$FRESH" && MUTANTS_SHARDS="$MUTANTS_SHARDS" MUTANTS_ARGS="$MUTANTS_ARGS" sh /app/scripts/gate/mutants-run.sh /app /report

FROM scratch AS mutants-report
COPY --from=mutants-run /report /

# The coverage map (0.20, plans: "Coverage as a map, not a gate"; the weekly set's coverage step): the files no test
# reaches, never a percentage and never a failure. cargo-llvm-cov, one version, built once on the pinned toolchain and kept
# apart from the commit's files, as cargo-mutants is.
FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS coverage-tool
RUN apk add --no-cache musl-dev
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry cargo install --locked --version 0.9.4 cargo-llvm-cov --root /llvm-cov

# The server's tests under instrumentation (cargo llvm-cov over nextest). An instrumented build is not the tests' own, and
# took over 21 GB unfinished (2026-12-22): its target is the stage's alone, thrown away with it (a weekly rebuild, no
# cache evicting the tests' and the mutants'), with no debug info and no incremental state. Under 30 GB free the server
# is not measured, said in the map (server-skipped.txt, the GB free), never a failure; nothing is trimmed to make room.
# A test that fails still reports (--ignore-run-fail): the map is not the tests' answer.
FROM proof AS coverage-server
COPY --from=coverage-tool /llvm-cov/bin/cargo-llvm-cov /usr/local/cargo/bin/cargo-llvm-cov
ENV CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
RUN rustup component add llvm-tools
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cratarr-sccache,target=/sccache \
    mkdir /report && free=$(df -Pk /app/server | awk 'NR==2 {print int($4 / 1048576)}') && \
    if [ "$free" -lt 30 ]; then echo "$free" >/report/server-skipped.txt; else \
      cd /app/server && { cargo llvm-cov nextest --locked --workspace --ignore-run-fail --lcov \
        --output-path /report/server.lcov >/report/server.log 2>&1; echo $? >/report/server-status; } && \
      rm -rf /app/server/target; fi

FROM scratch AS coverage-report
COPY --from=coverage-server /report /

FROM scratch AS generated-report
COPY --from=generated-types /made/types /types
COPY --from=generated-bridge /made/bridge /bridge

# The one-line edits a landing is timed by (0.19, decision 0114; the owner, 2026-12-06: timing kept as a series): the
# workspace built, then a line added at four heights of the crates and each built again with its tests
# (scripts/gate/edits.sh). Its own target, so no other stage's build warms it; incremental and with no compile cache between,
# a developer's edit loop, as the 2026-12-06 measure was. The stage passes: the gate's full tier takes its report out.
FROM proof AS edits-run
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-edits-target,target=/app/server/target     CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 EDITS_SERIES="jobs-$CARGO_BUILD_JOBS-debug-0" CARGO_INCREMENTAL=1 RUSTC_WRAPPER= sh /app/scripts/gate/edits.sh

FROM scratch AS edits-report
COPY --from=edits-run /report /

# Complexity by the tools' own rules (decision 0117): the server's by Clippy, as the lint table of server/Cargo.toml says (its
# complexity group and too_many_lines denied; Clippy's other groups are not the gate's), which type-checks every target as it
# goes, the fast tier's type check; its diagnostics as JSON, its status beside them, the step's answer (scripts/gate/held.mjs).
# Then production's build checked alone, the tests' feature off, so code only tests call warns as dead there: the server's
# warnings are read from both reports (scripts/gate/lists.mjs; the owner, 2026-12-16). Its own failure is that reader's.
FROM proof AS complexity-server
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && mkdir /report && { cargo clippy --locked --workspace --all-targets --message-format=json -- -A clippy::correctness -A clippy::suspicious -A clippy::style -A clippy::perf >/report/server.json; echo $? >/report/server-status; } && { cargo check --locked --workspace --lib --bins --message-format=json >/report/server-production.json || true; }

# Android's by detekt's CognitiveComplexMethod (android/detekt.yml), its command-line release from Maven Central, pinned
# and digest-checked, on a pinned Java runtime; its findings past its baseline (android/detekt-baseline.xml, decision 0117)
# as SARIF. Exit 2 is "findings past the baseline", an answer. A second run writes a fresh baseline beside the kept one,
# for scripts/gate/held.mjs to fail an entry no longer found.
FROM eclipse-temurin:21.0.10_7-jre-alpine@sha256:ad0cdd9782db550ca7dde6939a16fd850d04e683d37d3cff79d84a5848ba6a5a AS complexity-android
ADD --checksum=sha256:3afe89a11120303c73c9bdda3d8fe558dd9070a6937d27819ddc04b275381245 https://repo1.maven.org/maven2/io/gitlab/arturbosch/detekt/detekt-cli/1.23.8/detekt-cli-1.23.8-all.jar /detekt.jar
COPY android/detekt.yml android/detekt-baseline.xml /app/android/
COPY android/app/src /app/android/app/src
WORKDIR /app
RUN mkdir /report && cp android/detekt-baseline.xml /report/android-baseline.xml && \
    { java -jar /detekt.jar --config android/detekt.yml --input android/app/src --baseline android/detekt-baseline.xml --report sarif:/report/android.sarif; echo $? >/report/android-status; } && \
    { java -jar /detekt.jar --config android/detekt.yml --input android/app/src --baseline /report/android-baseline-fresh.xml --create-baseline >/dev/null || true; }

FROM scratch AS complexity-report
COPY --from=complexity-server /report /
COPY --from=complexity-android /report /

# The dependencies alone (0.19), compiling nothing: CI's own job, `docker build --target deny .`. Advisories are read fresh
# whenever it runs, so a crate found unsafe since fails the next commit that passed before.
FROM source AS deny
# git: cargo-deny's release binary fetches the advisory database through the git command line (its first gate run, 2026-12-07:
# "failed to spawn git"). Here only, so the stages the others start from keep their cache.
RUN apk add --no-cache git
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry cargo deny --locked check

# The end-to-end suite (decision 0093): the real server binary on a fresh copy of the fixture library, driven through
# its API. The test stage runs it too; this stage runs it alone: `docker build --target e2e .`. nextest filters by name, so
# `end_to_end` is every test of that suite (each ends its name so): no list here to forget one on.
FROM source AS e2e
COPY web/tests/fixtures /app/web/tests/fixtures
COPY shared /app/shared
# The Dockerfile itself: the server's test of the image's entrypoint and health check reads it (W4).
COPY Dockerfile /app/Dockerfile
COPY scripts/server-tests.sh /app/scripts/server-tests.sh
# Unoptimised and on the test stage's cache, as the tests are; its sources freshly timed as theirs are, so run after
# the tests it compiles the server's own crates again (a preview build runs it alone, before the image).
RUN --mount=type=cache,id=cratarr-cargo-registry,target=/usr/local/cargo/registry     --mount=type=cache,id=cratarr-target,target=/app/server/target     --mount=type=cache,id=cratarr-sccache,target=/sccache     sh -c "$FRESH" && sh /app/scripts/server-tests.sh e2e && sccache --show-stats

# The binary alone, to take out (the test server runs on it, with CRATARR_WEB_DIR at a built web/dist).
FROM scratch AS binary
COPY --from=build /cratarr-server /cratarr-server

FROM scratch
COPY --from=build /cratarr-server /cratarr-server
# The page as a folder beside the binary (0.11): a page-only change rebuilds no Rust, only this layer.
COPY --from=web /app/web/dist /web
ENV CRATARR_WEB_DIR=/web
ENV CRATARR_BIND=0.0.0.0:8080
# Settings and databases in /data, mounted from outside; an install sets its own `user` (the owner of its music).
ENV CRATARR_DATA_DIR=/data
USER 1000:1000
EXPOSE 8080
# Five minutes to start before a failed check counts: a first start that moves a database (the analysis side table,
# 2026-10-17: about 4.5 min from the RAID) must not be marked unhealthy halfway.
HEALTHCHECK --interval=30s --timeout=5s --retries=3 --start-period=300s CMD ["/cratarr-server", "--healthcheck"]
ENTRYPOINT ["/cratarr-server"]
