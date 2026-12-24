# Studio

A music studio for [Precursor](https://precursor.dev) on the Xous OS: eight tracks, a grid you change while it plays, nine ways to make a sound and a sampler, and ten songs to take apart. Every sound is worked out as it is needed, from whole numbers, or recorded by you.

Status: builds against xous-core without warnings, clippy-clean, host tests pass (`cd core && cargo test`). It has run on the real Xous, with its real audio server, in an emulator of the whole device. That emulator has a model of the audio chip, made for this, that writes down every sample the loudspeaker would get. **It has never been heard on a real device.** What changed when: [CHANGELOG.md](CHANGELOG.md).

## What it does

- **The first minute**: Enter makes up a song for you and plays it, `b` another one, `0` puts you on stage with it. Studio says so when it is opened for the first time.
- **Beat** (F1): 16 steps, eight tracks, 16 patterns. It opens with a beat already there. Space plays it, Enter puts a step in or takes it away, and the music doesn't stop for it.
- **Ideas** (F1 twice): surprise me, for one track or the whole band, always in key. Or do it by hand: hits spread evenly round a circle, notes that follow the chords, and on the chord track the chords of your key on two rows of letters, with the ones that go well next marked.
- **Two rows of letters are a piano.** If the song has a scale, only notes of that scale are on the keys. On the drum tracks they are drums, soft below and loud above. With `c` on, what you play is written into the pattern.
- **Every step has its own note, loudness, length, number of hits, slide and, on the last track, chord.** `v` holds a step: the knobs then change that step and no other, up to three knobs a step.
- **Sound** (F2): sixteen knobs and nine machines. Drum, Skin, Noise, Wave, Organ, Voice, Bell, String and Guitar. The Voice sings vowels, a different one on every step if you like, and its mouth moves. The wave is drawn as you turn. 42 ready-made sounds to start from.
- **Recordings** (F2 twice): from the microphone, from the pattern that plays, or one of six that come with it. Studio finds the pitch, so that the letters play it in tune, and the hits, so that a rhythm falls into slices and lands on the steps. Trim, loop without a seam, play backwards. Four to a song, six seconds together.
- **Song** (F3): the whole song on one screen, up to 48 parts, eight tracks, every note a dot. A part is a pattern, how often, how much higher, and who plays. Parts form sections with names: Verse 1, Chorus 2. Tempo, key, scale, swing, echo, and how far the kick pushes the rest down.
- **Mixer** (`9`): levels, echo, loudness meters, and for the whole mix loudness, low, high, a room, an old tape and volume, behind a limiter that looks ahead. One key listens to what you play and balances the tracks. A sound check shows how well the sound gets out.
- **Stage** (`0`): play the song live. Eight performers hop when they play; send one to sleep, sweep the whole mix, take the drums out, stutter, throw everything into the echo, or let the drums roll into the next bar. Choose the scene that comes next, or stay in one. Notes from the letters go on top.
- **Keep the take**: what you do on Stage is remembered. One key keeps it with the song, another plays it again, sample for sample.
- **Take it away** (`c` on Song): the song as one or two square codes that any phone reads as text, and that any Studio turns back into the song. Or open a door: a web page for others on your network, with the song and the take as sound files, and a box to send a song in.
- **Mark, copy, paste** (`B`, `C`, `V`): steps in a pattern, or parts and whole sections of a song.
- **Undo** (`,`) and again (`.`) for every change to the open song, about 200 back, for silenced tracks, and back to the song that was open before. A deleted song comes back too, as long as you stay on the list.
- **A lesson** (`b` on the list of songs): nine steps on the real pages, while it plays. It only watches, so there is no wrong key. At the end you have a song.
- **Ten songs**, written for this app: Night bus, Glass stairs, Tin robots, Low tide, Market day, Last train, Paper boats, Corner shop, Kite weather, Second helping.
- **A metronome** (`n` there) with bars that stay silent, to find out whether you keep time, and Enter to tap a tempo. **A tuner** (`m` there) that listens, or gives you the note.

## Keys

`∴` opens the system menu and never reaches the app.

| Where | Key | Action |
|---|---|---|
| Everywhere | Space | Play or stop. A pattern on Beat and Sound, the song on Song and Stage |
| | F1 F2 F3 | Beat, Sound, Song. Again: ideas, recordings, all songs |
| | F4 | Back to Beat; from there, leave |
| | `a` to `l`, `q` to `p` | Play. With Shift: loud |
| | `z` `x` | Octave down, up |
| | `1` to `8` | Go to a track. On Stage: silence it or bring it back |
| | `9` `0` | Mixer, Stage |
| | `!` | Silence this track |
| | `,` `.` | Undo, do it again |
| | `?` | All keys |
| Beat | arrows | Move. Above the first track is the row of patterns |
| | Enter, Backspace | Put a step or take it away, take it away |
| | `b`, `n` `m` | Next thing about the step, less, more. `N` `M`: a lot |
| | `c` | Write what is played |
| | `v` | Hold this step and go to its knobs |
| | `C` `V` | Copy and paste a track, or a pattern from the row of patterns |
| | `B` | Mark steps; arrows stretch it. Twice: the whole pattern. Then `C`, `n` `m`, Backspace |
| Ideas | Enter, `b` | Surprise me: this track, the whole band |
| | ↑ ↓, ← → or `n` `m` | Choose a line, turn it |
| | Backspace | The track as it was |
| | on the chord track | `a` to `j` and `q` to `u`: chords. ← → which place, ↑ ↓ how they are played, Backspace: empty it |
| Sound | ← → | Choose a knob |
| | ↑ ↓, `n` `m` | Turn it by five, by one |
| | Enter | One row down |
| | `v`, `b` | Hold a step, the next step |
| | Backspace | On a held step: this knob as the track has it |
| Recordings | ↑ ↓, ← → or `n` `m`, Enter | Choose a line, change it, do it |
| | Backspace | Remove the recording. `,` brings it back |
| Song | arrows | Move. Above the tracks are the patterns, above those the settings |
| | Enter, Backspace | Track in or out. On the pattern: open it, remove the part. At the end: one more part |
| | `b`, `n` `m` | Next thing about the part, less, more |
| | `B` | Mark parts; ← → stretch it. Twice: the whole section |
| | `C` `V` | Copy and step behind it, paste before this part |
| | `c` | Take the song away. There: ← → squares, Enter opens the door and shuts it |
| Songs | Enter, Backspace | Open, delete one of your own (it asks). `,` brings it back |
| | `b` `n` `m` | Lesson, metronome, tuner |
| Metronome | ↑ ↓, ← →, Space | Choose a line, change it, start and stop |
| | Enter, `c` | Tap the tempo, give it to the open song |
| Tuner | ← → ↑ ↓, `1` to `6` | Another note, a guitar string |
| | Space, Enter | Give me the note, listen to me |
| Mixer | ← →, ↑ ↓, `n` `m`, Enter | Track or dial, level, echo, silent or not |
| | `b` `v` `c` | Balance the tracks, only this one, sound check |
| Stage | ↑ ↓, Enter | Sweep the mix, sweep off |
| | ← →, `v` | Choose the next scene, stay in this one |
| | `b` `n` `m` `z` | Drums out, stutter, into the echo, a drum fill |
| | `c` `x` Backspace | Keep the take, play it, throw it away |

## Measured

On a computer, by the tests and by `tools/cycles`:

- **In tune** within 0.02 cents, over the five octaves from A1 to A6, for sine, saw, bell, strings, organ, voice and guitar.
- **No false tones** louder than 53 dB below the note, for every wave, bell and organ setting tried; 45 dB for the voice.
- **Vowels** have their two lowest humps where tables of measured voices have them.
- **The room** dies away evenly, over 0.6 seconds at 20 and 2.7 at 100.
- **No clicks**: starting, starting again and stopping never jump by more than the notes themselves do plus a thirtieth of full loudness. The same for letting go of the sweep, a turn of the volume, and opening another song under a sounding note.
- **Always the same**: a song gives the same samples however many are asked for at once. Checksums of all ten are in `core/tests/checksums.txt`.
- **A take is the same again**: 60 songs played live with 40 random moves each, saved, opened and played again: 4.1 million samples, none different.
- **Processor**: 1,550 to 2,450 cycles a sample on average for nine of the songs, 3,390 for Paper boats. Every sound at its most expensive, eight at once, with room and tape: 5,600 for organs, the worst. The device has 12,500. This is a RISC-V program run in a counting simulator with guessed costs for memory and multiplication; cache misses are not counted, so the real number will be higher.
- **A day of random playing**, four times: 24 hours and 88,000 keys each, nothing stuck, never past the limit, and no crackle that the test's ruler finds. The ruler finds every bad sample in a smooth sound, but only a few in a hundred in loud music, so it shows what goes wrong often, not what goes wrong once. And ten minutes of random keys in the emulator, with saving in between: no gap in the sound.
- **Memory**: at most 230 KB, after 3,000 random keys and with the recordings full and the longest take there is.
- **Recordings**: the pitch is found within 1 cent for steady tones from 75 to 820 Hz, and any recording plays any note within 1 cent.
- **The sound file is the song**: the same samples as from the loudspeaker at full volume, once through and to the end, for every song and for a take.
- **Square codes** are dot for dot those of another program, in all 21 sizes, and the Mac's own reader reads them off pictures of the screen. 3,000 damaged texts: every one refused, or not really damaged.
- **The metronome** has as many beats in a minute as it says, each within a hundredth of a second of where it belongs.
- **The tuner** is within 1 cent from C2 to B5, for made-up tones with a little noise, soft and loud.
- **In key**: 600 surprises for every track, in every key and scale, had no note outside it. Every note of a tune that falls on a half bar belongs to the chord.
- **Nothing flashes**: every page of every song played for 25 seconds, and no piece of the screen 42 dots wide turned dark and light more than three times in a second.

## Storage

| PDDB dictionary | Key | Contents |
|---|---|---|
| `studio.songs` | `song.00` and on | One song each, 1 to 5 KB, up to 6 more with a take, with a version and a checksum |
| | `open` | Which song was open |
| | `tape.NN.` and a number | A recording of song NN, up to 48 KB, with a checksum. It never changes |
| | `volume` | One byte |

- The songs that come with it can't be changed. The first change makes a song of your own, named "My night bus" for example. There is room for 24.
- Saved two seconds after the last key, a minute while music plays (writing might make it stumble), when the list of songs is opened, and on leaving the app.
- A song that is damaged, or that a newer version wrote, stays in the list and is never written over.
- If saving fails, it says so, keeps the song open and tries again. It won't open another one until it is saved.
- A deleted song is really deleted when you leave the list of songs, or the app.
- When a base is closed, its songs disappear from the list, and from the screen.

## Limitations

- Never heard on a real device, and not timed on one.
- Where there is no loudspeaker, in hosted mode for example, it plays in silence and says so. The tempo is then only roughly right.
- 8,000 samples a second, one channel. Nothing above 4 kHz can be heard: hats and cymbals are darker than you may be used to.
- On the device a key should be heard about 0.13 seconds later: three blocks of sound wait their turn, more if something holds it up.
- Recordings are kept in eight bits and at 8,000 samples a second: about like a telephone. More than an octave above where they were made they get rough.
- The microphone has only been tried in the emulator, with a sound file in its place. That goes for the tuner as well: it has never heard a string.
- One note at a time on each track, except the last, which plays chords of up to four.
- The door has been tried with real connections on a computer, and on real Xous in the emulator with a program on the same machine as the caller. Not over the device's own wireless network: the emulator has none.
- The page behind the door isn't encrypted. Recordings don't come along in a song's text.
- The audio chip hands out what the microphone hears whenever it takes sound. Studio throws that away unless the page says it is recording.

## Building

Builds inside a [xous-core](https://github.com/betrusted-io/xous-core) tree. With [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit):

```bash
bin/integrate --xous-root ~/xous-core --grade precursor-studio
```

Host tests alone: `cd core && cargo test`. In `core/`, all songs as sound files: `cargo run --release --example wav <folder>`. All screens as pictures: `cargo run --release --example shots <folder>`.

## Layout

```
core/src/math.rs      sines, powers, wave tables, in whole numbers
core/src/voice.rs     the nine machines, filter, envelopes
core/src/space.rs     room and tape
core/src/engine.rs    time, mixing, echo, stage tricks, limiter
core/src/tape.rs      recordings: pitch, hits, starting and stopping by itself
core/src/tapes.rs     the six that come with it
core/src/feed.rs      how much sound to keep ready
core/src/song.rs      what a song is, and how it is written down
core/src/songs.rs     the ten songs
core/src/kit.rs       ready-made sounds
core/src/studio.rs    what the keys do, undo
core/src/studio/arrange.rs  marking, copying, pasting, the song page
core/src/show.rs      takes: what was done on stage, and when
core/src/ideas.rs      chords that fit, even rhythms, surprises
core/src/studio/ideas.rs  the page for them
core/src/studio/stage.rs  playing live
core/src/away.rs      songs as text, the sound file, the page behind the door
core/src/pack.rs      making a song small, and writing it in letters
core/src/qr.rs        square codes
core/src/studio/away.rs  the page for them
core/src/studio/tools.rs  metronome and tuner
core/src/studio/lesson.rs  the first beat
core/src/desk.rs      opening and saving songs
core/src/screens.rs   every screen
core/src/picture.rs   drawing, and what changed since the last picture
core/src/font.rs      letters, made by tools/font
src/main.rs           GAM registration and message loop
src/app.rs            glue: keys, storage, screen
src/player.rs         the engine, shared with the sound thread
src/door.rs           the thread that answers the network
src/sound.rs          the thread that feeds the audio chip
tools/cycles          counts cycles on a simulated RISC-V
capture.py            Renode capture sequence (not yet run)
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
