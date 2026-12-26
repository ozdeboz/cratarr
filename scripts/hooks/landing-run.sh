# The landing's check for the hooks (docs/plans.md, "The gate after the week of 2026-12-15": nothing lands untested).
# Sourced by reference-transaction and pre-push, with `top` set to the repository's root. The protected branches are the
# globs of `git config --get-all cratarr.landedRefs` (each machine names its own 0.20 line there); none set, main and
# release/*.

landing_globs() { git config --get-all cratarr.landedRefs || printf '%s\n' refs/heads/main 'refs/heads/release/*'; }

# landing_check <ref> <commit>: 0 when the ref is no protected branch, the update deletes it, its commit may land
# (scripts/gate/landable.sh) or the owner's override lets it (GATE_LAND_OVERRIDE='<the owner's words>', kept on the
# tree's gate note as a landing-override line); else 1, saying what is not green.
landing_check() {
  case "$2" in *[!0]*) ;; *) return 0 ;; esac
  protected=
  set -f
  for g in $(landing_globs); do
    case "$1" in $g) protected=1 ;; esac
  done
  set +f
  [ -n "$protected" ] || return 0
  if said=$(sh "$top/scripts/gate/landable.sh" "$2" 2>&1); then return 0; fi
  if [ -n "${GATE_LAND_OVERRIDE:-}" ]; then
    printf 'landing-override %s %s: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$2" "$GATE_LAND_OVERRIDE" |
      git notes --ref=gate append -F - "$(git rev-parse "$2^{tree}")"
    echo "landing: $1 to $2 let through by GATE_LAND_OVERRIDE" >&2
    return 0
  fi
  echo "landing: $1 to $2 refused: its tree is not proven for landing (scripts/gate/landable.sh); not green:" >&2
  printf '%s\n' "$said" >&2
  return 1
}
