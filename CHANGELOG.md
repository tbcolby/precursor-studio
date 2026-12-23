# Changes

## 0.3.0: Record

- **The microphone is an instrument.** Press F2 twice, choose "Record the microphone" and sing. It starts by itself at the first sound and stops after a second of silence, evens out the loudness, and finds the pitch: the letters then play it in tune, whatever note you sang.
- **Recordings fall into pieces.** Studio finds the hits in a rhythm. Each letter plays one, and "Put the slices on the steps" writes them into the pattern where they were. A beat made with the mouth becomes a beat you can change.
- **Record this pattern** takes one bar of what Studio itself plays, to the sample, and puts it on a track.
- **Six ready-made recordings**, for places without a microphone: a sung note, a mouth beat, a whistle, a coffee cup, a small choir, rain on tin. Nobody recorded them, they are worked out.
- Start, length, 2 to 16 even slices or one at every hit, and four ways round: once, as long as the note, in a loop without a seam, backwards. Each step can have its own.
- Up to four recordings and six seconds a song. They are kept beside the song and go with it.
- The microphone is only listened to while the page says so.
- Uses up to 313 KB of memory with the recordings full, instead of 277.

## 0.2.0: Hear it right

- **A limiter that can't crackle.** It sees two milliseconds ahead and turns the whole mix down before a peak arrives, in a straight line, then lets go slowly. The old one bent the loudest waves instead, and that could be heard.
- **The mixer** has a row for the whole mix: Loud, Low, High and Volume, and shows how many decibels are held back. The volume belongs to the device and is remembered.
- **`b` on the mixer balances the tracks.** Studio listens while you play and sets the eight levels so that they sit as far apart as in a good mix. `,` puts them back.
- **`v` on the mixer** lets only one track be heard, and brings the others back.
- **Sound check** (`c` on the mixer) plays four tones and then everything at once, and shows how the sound gets out: blocks ready, whether it ran out, how much of the time is used, samples a second.
- **Keys are heard sooner.** Three blocks of sound wait instead of six, so 0.13 seconds instead of 0.22. If something holds Studio up it keeps more ready, and goes back to less when it has been calm.
- The meters show loudness as ears take it.
- The new limiter and dials cost about 140 cycles a sample, a hundredth of the processor.
- Songs from 0.1.0 open as they are. They sound a little cleaner where they were loudest.

## 0.1.0: Studio

- Eight tracks, 16 steps, five machines, 26 sounds, songs of up to 48 rows, a mixer, a stage with eight performers, undo, and six songs.
