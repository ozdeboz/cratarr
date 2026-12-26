# How to add analysis from AudioMuse-AI or Beat This!

Cratarr analyses every track itself: loudness, tempo, waveform, and what the visuals move to. Two outside projects add more.
Neither is part of Cratarr or needed to run it: each runs as its own software, usually on a stronger computer, and hands its
results to Cratarr as files in the data folder. Without them, what they add is missing and everything else works as usual.

| | Adds | Without it |
| --- | --- | --- |
| [AudioMuse-AI](https://github.com/NeptuneHub/AudioMuse-AI) | Mood, energy, danceability, style and key per track; similarity by sound for radio, crates and Home | Those filters and sections are empty; radio and similarity go by tags, tempo and listening |
| [Beat This!](https://github.com/CPJKU/beat_this) | Beats and downbeats as the model hears them, for the visuals | The visuals keep the beat grid of Cratarr's own analysis |

## AudioMuse-AI

1. **Run AudioMuse-AI** over your music, as its own documentation says. Its track map matches each of its tracks to Cratarr's
   own track id (`tr-…`), which is what Cratarr reads by.
2. **Export its results** with `tools/audiomuse_export.py`, on the computer where AudioMuse-AI's database runs. It reads that
   database and writes the file Cratarr takes in; `--copy-to` copies it to `<data>/audiomuse/audiomuse.jsonl` on the server, only
   when it changed. `--help` lists its options.
3. **Run the export again on a schedule** (every 30 minutes, for example). Cratarr takes in the whole file whenever it changes.

What Cratarr does with the results is in [decision 0054](../decisions/0054-audiomuse-import.md).

## Beat This!

### On another computer

Run `tools/beat_this_pass.py` where Beat This! is installed (`pip install beat_this`), with `--data` naming Cratarr's data folder
over SSH. It hears the files Cratarr lists in `<data>/beats/wanted.jsonl` and sends what it heard to `<data>/beats/in/`, where
Cratarr takes it in. `--help` lists its options.

### On the server itself

When the server has memory to spare (about 650 MB while it hears), switch it on in Settings → Libraries, or start Cratarr with
[`CRATARR_BEAT_THIS=on`](../reference/configuration.md#environment). Cratarr then hears new music itself.

Where the beats are used is in [decision 0049](../decisions/0049-pulse.md).
