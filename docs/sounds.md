# Sounds and music

A `.sound` is a sound effect, such as a jump or a coin. A `.song` is music. Both store notes and instruments instead of
recorded audio, so they are small and stay editable, and the game plays them directly. Create one with *New Sound…*
or *New Song…* in the command palette (⌘K). On Windows and Linux, use Ctrl instead of ⌘.

## Sound effects

Click *Coin*, *Jump*, *Laser* or another preset at the top until you find something close. Each click creates
a new variation, and ⌘Z goes back to the previous one. The dice create a random sound, and the wand changes the
current one slightly.

Draw in the steps below to set the pitch of each step, and in the band at the bottom to set its volume. Hold ⌥ to
erase. The sound plays after every change, and when you press Space.

The rest of the page has the instrument, with a graph and up to four knobs for each part. Click the light below a name to
turn a part on or off. Turning a knob also turns it on.

| Part | |
|---|---|
| Wave | The basic sound: smooth, buzzy, hollow or noise |
| Wave 2 | A second wave, layered with the first or modulating it |
| Envelope | Attack, decay, sustain and release |
| Filter | Removes high or low frequencies |
| Modulation | Pitch slides and vibrato |
| Drive | Warmth and distortion |
| Crush | Lo-fi, like an old console |
| Tape | The wobble of an old tape |
| Echo | Repeats the sound |
| Reverb | Adds the sound of a room |

Drag a knob up or down, hold ⇧ for fine control, and double-click to reset it. You can also drag in most graphs.

## Songs

The top half is the arrangement, with up to eight tracks. Each has a volume and a mute button. The bottom
half shows the notes of the selected pattern, or its instrument. Press ⇧⌘J to switch between them.

- **Double-click an empty space** in a track to create a pattern. Double-click a pattern to edit its notes.
- **Drag a pattern** to move it, or hold ⌘ to copy it. Drag its end to repeat it.
- **Right-click a pattern** to delete it, or a track name to rename or delete the track.
- **A pattern can appear more than once.** Changes apply everywhere it is used. Choose *Duplicate Pattern* in the pattern list
  for a separate copy.

Scroll to zoom in time, and drag with the middle button to pan. On a trackpad, pinch to zoom and scroll with two fingers to
pan. This works in the arrangement and in the notes, [as everywhere](files.md#zoom-and-pan).

### Notes

Click to add a note, and drag to make it longer. Drag a note to move it, or its end to change its length. Double-click
to delete it. Hold ⇧ and drag to select several, and hold ⌥ to ignore the grid. The stems at the bottom set the
velocity.

Lighter rows are in the key of the song. The dice add random notes in that key.

Drum tracks have a row for each drum. In *Instrument*, select a drum to edit its sound.

## Keyboard shortcuts

The rows from Z and Q play notes like a piano. Drums are on Z, X, C and so on.

| Shortcut | |
|---|---|
| Space | Play or stop |
| Home | Go to the start |
| ⌘L | Loop |
| - and = | Octave down or up |
| ⇧⌘J | Switch between notes and instrument |
| ← → ↑ ↓ | Move the selected notes. Hold ⇧ to move by a bar or an octave. |
| ⌘D | Duplicate |
| ⌘A | Select all notes |
| Delete | Delete |

## In a game

```ghost
import { Source } from "lumen:audio";

let coin = new Source("resources/coin.sound", "static");
let music = new Source("resources/town.song");

function load() {
    music.setLooping(true);
    music.play();
}

function collect() {
    coin.play();
}
```

A song can change while it plays. `music.setTrackVolume("Drums", 0)` mutes the drums, and `music.setTempo(160)`
speeds it up. See the reference for `Source`.

*Export as WAV* creates an audio file next to the original, for use in other apps. It never overwrites a file that
Lumen Studio didn't create.

## The file format

Both types use the same JSON. The names are those in the editor, and values that have their default are left out. Each note is a line with its start, length,
pitch and velocity. A beat has 96 ticks, and pitch 60 is middle C.

```json
{
  "format": "lumen-song",
  "version": 1,
  "tempo": 120,
  "tracks": [
    {
      "name": "Sound",
      "color": 0,
      "synth": { "envelope": { "decay": 0.58, "sustain": 0, "release": 0.58 } },
      "patterns": [
        {
          "name": "",
          "length": 384,
          "notes": [
            [0, 18, 79, 0.8],
            [18, 96, 83, 0.8]
          ]
        }
      ],
      "clips": [[0, 0, 384]]
    }
  ]
}
```
