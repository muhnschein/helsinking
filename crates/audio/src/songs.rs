use crate::Track;
use crate::score::{Comp, Groove, Lead, Section, Song};

const SILENT: Groove = Groove {
    kick: "",
    snare: "",
    hat: "",
    ride: "",
    tom: "",
    tamb: "",
    strum: "",
    bass: "",
    arp: "",
    comp: Comp::None,
};

const PLAIN: Section = Section {
    chords: "",
    lead: "",
    voice: Lead::Guitar,
    shift: -12,
    counter: "",
    groove: &SILENT,
    tremolo: false,
    fill: false,
    crash: false,
};

static TITLE_INTRO: Groove =
    Groove { kick: "X.......x.......", hat: "....x.......x...", bass: "R-------", arp: "02435342", ..SILENT };
static TITLE_BEAT: Groove = Groove {
    kick: "X.....x.X.......",
    snare: "....X.......X...",
    hat: "x.x.x.x.x.x.x.x.",
    tamb: "....x.......x...",
    strum: "x.x.D...x.x.D.u.",
    bass: "R--R5--a",
    comp: Comp::Hold,
    ..SILENT
};
static TITLE_WIDE: Groove = Groove {
    kick: "X.....x.X.....x.",
    snare: "....X.......X..g",
    ride: "X.x.X.x.X.x.X.x.",
    tamb: "..x...x...x...x.",
    strum: "D...D.u.D...D.u.",
    bass: "R-R-5-5a",
    comp: Comp::Hold,
    ..SILENT
};

static TITLE: Song = Song {
    bpm: 126.0,
    bar: 8,
    swing: 0.0,
    key: (9, true),
    tremolo: (0.28, 6.1),
    echo: (0.75, 0.30),
    trim: 0.86,
    loop_section: 1,
    sections: &[
        Section {
            chords: "Am | F | Dm | E7",
            lead: "-:8 | -:8 | -:8 | -:4 e4:2 g#4:2",
            groove: &TITLE_INTRO,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Am | Am | F | G | Am | C | Dm | E7",
            lead: "^a4:3 e5:3 d5:2 | c5:3 b4:1 a4:4 | c5:3 ~f5:3 e5:2 | d5:3 c5:1 b4:4 |
                   ^a4:3 e5:3 d5:2 | c5:3 d5:1 ~e5:4 | f5:2 e5:2 d5:2 c5:2 | ~b4:5 g#4:3",
            groove: &TITLE_BEAT,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Am | Am | F | G | Am | C | Dm E7 | Am",
            lead: "^a4:3 e5:3 d5:2 | c5:3 b4:1 a4:4 | c5:3 ~f5:3 e5:2 | d5:3 c5:1 b4:4 |
                   ^a4:3 e5:3 d5:2 | c5:3 d5:1 ~e5:4 | f5:2 e5:2 d5:2 b4:2 | ~a4:6 -:2",
            counter: "-:8 | -:4 e5:2 g5:2 | a5:8 | g5:8 | -:8 | g5:8 | a5:4 g#5:4 | a5:6 -:2",
            groove: &TITLE_BEAT,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "F | C | G | Am | F | C | Dm | E7",
            lead: "~a5:4 g5:2 f5:2 | e5:6 c5:2 | d5:3 e5:1 f5:2 d5:2 | ~e5:8 |
                   ~a5:4 g5:2 a5:2 | g5:4 e5:4 | f5:3 e5:1 d5:2 c5:2 | b4:3 g#4:1 b4:2 d5:2",
            counter: "c5:8 | g4:8 | b4:8 | c5:4 a4:4 | c5:8 | e5:4 c5:4 | a4:8 | g#4:8",
            groove: &TITLE_WIDE,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Am | Am | F | G | Am | C | Dm E7 | Am",
            lead: "^a4:3 e5:3 d5:2 | c5:3 b4:1 a4:4 | c5:3 ~f5:3 e5:2 | d5:3 c5:1 b4:4 |
                   ^a4:3 e5:3 d5:2 | c5:3 d5:1 ~e5:4 | f5:2 e5:2 d5:2 b4:2 | ~a4:8",
            counter: "a5:8 | e5:8 | f5:8 | g5:8 | a5:8 | g5:8 | f5:4 g#5:4 | a5:8",
            groove: &TITLE_WIDE,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Am | F | Dm | E7",
            lead: "-:2 e4:2 a4:2 b4:2 | c5:6 a4:2 | -:2 d4:2 f4:2 a4:2 | ~g#4:4 b4:4",
            groove: &TITLE_INTRO,
            fill: true,
            ..PLAIN
        },
    ],
};

static MARKET_BEAT: Groove = Groove {
    kick: "X.......X.......",
    snare: "....X.......X.g.",
    hat: "x.x.x.x.x.x.x.x.",
    tamb: "....x.......x...",
    strum: "....D..u....D.u.",
    bass: "R--R5--a",
    comp: Comp::Offbeat,
    ..SILENT
};
static MARKET_SKIP: Groove = Groove {
    kick: "X.....x.X.......",
    snare: "....X.......X...",
    ride: "X.x.X.x.X.x.X.x.",
    tamb: "..x...x...x...x.",
    strum: "D.u.D.u.D.u.D.u.",
    bass: "R-3-5-3a",
    comp: Comp::Hold,
    ..SILENT
};
static MARKET_DANCE: Groove = Groove {
    kick: "X.......X.......",
    snare: "....X.......X...",
    hat: "..o...o...o...o.",
    tamb: "x.x.x.x.x.x.x.x.",
    strum: "....D.......D...",
    bass: "R---5---",
    comp: Comp::None,
    ..SILENT
};

static KAUPPATORI: Song = Song {
    bpm: 166.0,
    bar: 8,
    swing: 0.0,
    key: (2, false),
    tremolo: (0.16, 6.6),
    echo: (0.5, 0.24),
    trim: 0.76,
    loop_section: 1,
    sections: &[
        Section {
            chords: "D | G | D | A7",
            lead: "d4:2 a4:2 f#4:1 a4:1 d5:2 | b4:3 a4:1 g4:4 |
                   d4:2 a4:2 f#4:1 a4:1 d5:2 | e5:2 c#5:2 a4:4",
            groove: &MARKET_DANCE,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "D | D | G | A7 | D | Bm | E7 | A7",
            lead: "f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 e5:1 d5:2 a4:2 |
                   b4:1 d5:1 ^g5:2 f#5:1 g5:1 e5:2 | c#5:3 d5:1 ~e5:4 |
                   f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 g5:1 f#5:2 d5:2 |
                   e5:3 d5:1 b4:2 g#4:2 | a4:4 c#5:2 e5:2",
            groove: &MARKET_BEAT,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "D | D | G | A7 | D | Bm | Em A7 | D",
            lead: "f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 e5:1 d5:2 a4:2 |
                   b4:1 d5:1 ^g5:2 f#5:1 g5:1 e5:2 | c#5:3 d5:1 ~e5:4 |
                   f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 g5:1 f#5:2 d5:2 |
                   e5:2 g5:2 e5:2 c#5:2 | ~d5:6 -:2",
            counter: "-:4 f#5:4 | a5:8 | b5:8 | a5:8 | -:4 f#5:4 | d5:8 | g5:4 e5:4 | f#5:6 -:2",
            groove: &MARKET_BEAT,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "G | G | D | D | G | Bm | E7 | A7",
            lead: "b4:4 d5:4 | ~g5:6 f#5:2 | f#5:3 g5:1 a5:4 | f#5:6 d5:2 |
                   ~b5:4 a5:2 g5:2 | f#5:4 d5:4 | e5:3 f#5:1 g#5:2 b5:2 | a5:4 g5:2 e5:2",
            counter: "d5:8 | b4:8 | a4:8 | a4:4 d5:4 | d5:8 | b4:8 | g#4:8 | c#5:8",
            groove: &MARKET_SKIP,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "D | D | G | A7 | D | Bm | Em A7 | D",
            lead: "f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 e5:1 d5:2 a4:2 |
                   b4:1 d5:1 ^g5:2 f#5:1 g5:1 e5:2 | c#5:3 d5:1 ~e5:4 |
                   f#4:1 a4:1 ^d5:2 c#5:1 d5:1 e5:2 | f#5:3 g5:1 f#5:2 d5:2 |
                   e5:2 g5:2 e5:2 c#5:2 | ~d5:4 c#5:2 b4:2",
            counter: "f#5:8 | a5:8 | g5:8 | e5:8 | f#5:8 | d5:8 | g5:4 e5:4 | f#5:8",
            groove: &MARKET_BEAT,
            ..PLAIN
        },
        Section {
            chords: "Bm | Bm | Em | Bm | Em | Bm | E7 | A7",
            lead: "f#5:2 b5:2 a#5:1 b5:1 c#6:2 | d6:3 c#6:1 b5:4 |
                   e5:2 g5:2 f#5:1 g5:1 a5:2 | b5:3 a5:1 f#5:4 |
                   g5:2 b5:2 a5:1 g5:1 f#5:2 | f#5:3 e5:1 d5:4 |
                   e5:2 g#5:2 b5:2 g#5:2 | a5:2 g5:2 e5:2 c#5:2",
            voice: Lead::Accordion,
            groove: &MARKET_DANCE,
            fill: true,
            ..PLAIN
        },
    ],
};

static WALTZ_MIST: Groove = Groove { bass: "R-----", arp: "024531", comp: Comp::Pad, ..SILENT };
static WALTZ: Groove = Groove {
    kick: "X...........",
    snare: "....x...x...",
    hat: "....x...x.x.",
    tamb: "....x...x...",
    strum: "....D...D...",
    bass: "R-----5-----",
    comp: Comp::Hold,
    ..SILENT
};
static WALTZ_SUN: Groove = Groove {
    kick: "X.........x.",
    snare: "....x...x...",
    ride: "X...x.x.x...",
    tamb: "..x...x...x.",
    strum: "....D.u.D.u.",
    bass: "R---5-R-3-5a",
    arp: "024535",
    comp: Comp::Hold,
    ..SILENT
};

static SEURASAARI: Song = Song {
    bpm: 178.0,
    bar: 6,
    swing: 0.12,
    key: (2, true),
    tremolo: (0.34, 5.4),
    echo: (1.0, 0.28),
    trim: 0.84,
    loop_section: 1,
    sections: &[
        Section {
            chords: "Dm | Dm | Bb | Bb | Gm | Gm | A7 | A7",
            lead: "-:6 | -:6 | -:6 | -:6 | -:6 | -:6 | -:2 a4:2 b4:2 | c#5:2 e5:4",
            groove: &WALTZ_MIST,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Dm | Dm | Dm | Dm | Gm | Gm | A7 | A7 |
                     Dm | Dm | Bb | F | Gm | A7 | Dm | A7",
            lead: "^a4:4 d5:2 | ~f5:4 e5:2 | d5:4 a4:2 | a4:6 |
                   ^bb4:4 d5:2 | ~g5:4 f5:2 | e5:4 c#5:2 | ~e5:6 |
                   ^a4:4 d5:2 | ~f5:4 g5:2 | f5:4 d5:2 | c5:4 a4:2 |
                   bb4:3 c5:1 d5:2 | c#5:3 d5:1 e5:2 | ~d5:6 | -:2 c#5:2 e5:2",
            groove: &WALTZ,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Dm | Dm | Dm | Dm | Gm | Gm | A7 | A7 |
                     Dm | Dm | Bb | F | Gm | A7 | Dm | Dm",
            lead: "^a4:4 d5:2 | ~f5:2 g5:1 f5:1 e5:2 | d5:4 a4:2 | a4:6 |
                   ^bb4:4 d5:2 | ~g5:2 a5:1 g5:1 f5:2 | e5:4 c#5:2 | ~e5:6 |
                   ^a4:4 d5:2 | ~f5:4 g5:2 | f5:2 e5:1 d5:1 bb4:2 | c5:4 a4:2 |
                   bb4:3 c5:1 d5:2 | c#5:3 d5:1 e5:2 | ~d5:6 | -:6",
            counter: "-:6 | a4:6 | f4:6 | -:2 d5:2 f5:2 | g5:6 | bb5:6 | a5:6 | g5:4 e5:2 |
                      f5:6 | a5:6 | bb5:6 | a5:6 | g5:6 | e5:6 | f5:4 e5:2 | d5:6",
            groove: &WALTZ,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "F | F | C7 | C7 | Gm | Gm | C7 | F |
                     Bb | Bb | F | Dm | Gm | E7 | A7 | A7",
            lead: "c5:2 f5:2 a5:2 | ~a5:4 g5:2 | g5:4 e5:2 | bb4:2 c5:2 e5:2 |
                   d5:2 g5:2 bb5:2 | ~bb5:4 a5:2 | g5:3 f5:1 e5:2 | f5:6 |
                   d5:2 f5:2 bb5:2 | ~bb5:4 a5:2 | a5:4 f5:2 | d5:4 f5:2 |
                   g5:3 f5:1 d5:2 | e5:2 g#5:2 b5:2 | ~a5:6 | g5:2 e5:2 c#5:2",
            voice: Lead::Accordion,
            shift: 0,
            groove: &WALTZ_SUN,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Dm | Dm | Dm | Dm | Gm | Gm | A7 | A7 |
                     Dm | Dm | Bb | F | Gm | A7 | Dm | A7",
            lead: "^a4:4 d5:2 | ~f5:2 g5:1 f5:1 e5:2 | d5:4 a4:2 | a4:6 |
                   ^bb4:4 d5:2 | ~g5:2 a5:1 g5:1 f5:2 | e5:4 c#5:2 | ~e5:6 |
                   ^a4:4 d5:2 | ~f5:4 g5:2 | f5:2 e5:1 d5:1 bb4:2 | c5:4 a4:2 |
                   bb4:3 c5:1 d5:2 | c#5:3 d5:1 e5:2 | ~d5:6 | -:2 c#5:2 e5:2",
            counter: "d5:6 | a4:6 | f4:6 | a4:2 d5:2 f5:2 | g5:6 | bb5:6 | a5:6 | g5:4 e5:2 |
                      f5:6 | a5:6 | bb5:6 | a5:6 | g5:6 | e5:6 | f5:4 e5:2 | c#5:6",
            groove: &WALTZ_SUN,
            ..PLAIN
        },
    ],
};

static SURF_TOMS: Groove =
    Groove { kick: "X.......X.......", tom: "L..l..l.h.l.l.l.", bass: "R--5--8-R--3R---", ..SILENT };
static SURF: Groove = Groove {
    kick: "X.......X.x.....",
    snare: "....X.x.....X...",
    ride: "X.x.X.x.X.x.X.x.",
    tamb: "....x.......x...",
    strum: "D..uD.u.D..uD.u.",
    bass: "RRRR55RR",
    comp: Comp::None,
    ..SILENT
};
static SURF_WIDE: Groove = Groove {
    kick: "X.....x.X.....x.",
    snare: "....X.......X.g.",
    ride: "X.x.X.x.X.x.X.x.",
    tamb: "x.x.x.x.x.x.x.x.",
    strum: "D...D.u.D...D.u.",
    bass: "R-R-5-5a",
    comp: Comp::Hold,
    ..SILENT
};
static SURF_ROLL: Groove = Groove {
    kick: "X.......X.x.....",
    snare: "....X.x.....X...",
    tom: "l.l.l.l.h.h.l.l.",
    tamb: "x.x.x.x.x.x.x.x.",
    strum: "x.x.D.x.x.x.D.u.",
    bass: "RRRRRRRa",
    comp: Comp::Hold,
    ..SILENT
};

static SUOMENLINNA: Song = Song {
    bpm: 154.0,
    bar: 8,
    swing: 0.0,
    key: (4, true),
    tremolo: (0.30, 7.0),
    echo: (0.75, 0.32),
    trim: 0.74,
    loop_section: 1,
    sections: &[
        Section {
            chords: "Em | Em | C | B7",
            lead: "e4:3 b4:3 a4:2 | g4:3 f#4:1 e4:4 | e4:3 g4:3 e4:2 | d#4:4 f#4:2 a4:2",
            groove: &SURF_TOMS,
            fill: true,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Em | Em | D | D | C | C | B7 | B7",
            lead: "^b4:6 e5:2 | ~g5:3 f#5:1 e5:4 | f#5:3 e5:1 d5:4 | ~a4:8 |
                   ^c5:6 e5:2 | ~g5:3 f#5:1 e5:2 c5:2 | d#5:3 e5:1 f#5:4 | b4:4 d#5:2 f#5:2",
            groove: &SURF,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Em | Em | D | D | C | Am | B7 | Em",
            lead: "^b4:6 e5:2 | ~g5:3 f#5:1 e5:4 | f#5:3 e5:1 d5:4 | ~a4:8 |
                   ^c5:6 e5:2 | ~a5:3 g5:1 e5:4 | f#5:3 e5:1 d#5:4 | ~e5:8",
            counter: "-:8 | b4:8 | a4:8 | f#5:4 d5:4 | e5:8 | c5:8 | b4:8 | b4:4 g4:4",
            groove: &SURF,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "G | D | C | G | Am | Em | F#7 | B7",
            lead: "d5:4 ~g5:4 | f#5:3 g5:1 a5:4 | ~g5:4 e5:2 c5:2 | d5:8 |
                   c5:4 e5:4 | ~g5:3 f#5:1 e5:4 | e5:3 c#5:1 a#4:4 | b4:2 d#5:2 f#5:2 a5:2",
            counter: "b4:8 | d5:8 | e5:8 | b4:8 | a4:8 | b4:8 | c#5:8 | d#5:8",
            groove: &SURF_WIDE,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Em | Em | Am | Em | C | D | B7 | B7",
            lead: "e5:4 g5:4 | b5:6 a5:2 | c6:4 a5:4 | b5:4 g5:2 e5:2 |
                   c5:4 e5:4 | d5:2 e5:2 f#5:2 a5:2 | b5:4 a5:4 | f#5:2 d#5:2 b4:4",
            tremolo: true,
            groove: &SURF_ROLL,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Em | Em | D | D | C | Am | B7 | Em",
            lead: "^b4:6 e5:2 | ~g5:3 f#5:1 e5:4 | f#5:3 e5:1 d5:4 | ~a4:8 |
                   ^c5:6 e5:2 | ~a5:3 g5:1 e5:4 | f#5:3 e5:1 d#5:4 | ~e5:6 d#5:2",
            counter: "g4:8 | b4:8 | a4:8 | f#5:4 d5:4 | e5:8 | c5:8 | b4:8 | b4:8",
            groove: &SURF_WIDE,
            crash: true,
            ..PLAIN
        },
    ],
};

static ICE: Groove = Groove { arp: "02457542", bass: "R-------", comp: Comp::Pad, ..SILENT };
static AURORA: Groove = Groove {
    kick: "X.....x...x.....",
    snare: "........X.......",
    hat: "x.x.x.x.x.x.x.x.",
    tamb: "....x.......x...",
    strum: "D.......D.....u.",
    bass: "R--R--R-",
    arp: "02457542",
    comp: Comp::Pad,
    ..SILENT
};
static AURORA_FULL: Groove = Groove {
    kick: "X.....x.X.x.....",
    snare: "....X.......X...",
    ride: "X.x.X.x.X.x.X.x.",
    tom: "..............ll",
    tamb: "..x...x...x...x.",
    strum: "D..uD.u.D..uD.u.",
    bass: "RRRRR55a",
    arp: "02457542",
    comp: Comp::Pad,
    ..SILENT
};
static ICE_TOMS: Groove = Groove {
    kick: "X...........x...",
    tom: "L.....l.h.....l.",
    tamb: "....x.......x...",
    bass: "R-----R-",
    arp: "02457542",
    comp: Comp::Pad,
    ..SILENT
};

static HARMAJA: Song = Song {
    bpm: 146.0,
    bar: 8,
    swing: 0.0,
    key: (11, true),
    tremolo: (0.36, 5.8),
    echo: (0.75, 0.36),
    trim: 0.83,
    loop_section: 1,
    sections: &[
        Section {
            chords: "Bm | G | Bm | F#7",
            lead: "-:8 | -:8 | b4:3 f#5:3 e5:2 | d5:3 c#5:1 a#4:4",
            voice: Lead::Kantele,
            shift: 0,
            groove: &ICE,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Bm | Bm | G | A | Bm | E | G | F#7",
            lead: "^b4:4 ~f#5:4 | e5:3 d5:1 c#5:4 | d5:4 ~g5:4 | f#5:3 e5:1 c#5:4 |
                   ^b4:4 ~f#5:4 | g#5:6 f#5:2 | ~b5:4 a5:2 g5:2 | f#5:4 a#4:4",
            groove: &AURORA,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Bm | Bm | G | A | Bm | E | G A | Bm",
            lead: "^b4:4 ~f#5:4 | e5:3 d5:1 c#5:4 | d5:4 ~g5:4 | f#5:3 e5:1 c#5:4 |
                   ^b4:4 ~f#5:4 | g#5:6 f#5:2 | g5:3 f#5:1 e5:2 c#5:2 | ~b4:8",
            counter: "-:8 | f#4:8 | b4:8 | a4:8 | d5:8 | e5:8 | d5:4 e5:4 | f#5:8",
            groove: &AURORA,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "D | A | Em | Bm | G | D | E | F#7",
            lead: "~a5:6 f#5:2 | e5:6 c#5:2 | ~g5:6 e5:2 | d5:4 f#5:4 |
                   ~b5:6 a5:2 | f#5:4 a5:4 | g#5:4 b5:4 | ~a#5:8",
            counter: "f#5:8 | e5:8 | b4:8 | b4:8 | d5:8 | d5:8 | e5:8 | c#5:4 e5:4",
            groove: &AURORA_FULL,
            crash: true,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Bm | G | D | A | Em | Bm | C#7 | F#7",
            lead: "d5:2 c#5:2 b4:4 | b4:2 a4:2 g4:4 | a4:2 d5:2 f#5:4 | e5:6 d5:1 c#5:1 |
                   b4:2 e5:2 g5:4 | f#5:4 d5:4 | f5:4 g#5:4 | f#5:2 a#5:2 c#6:4",
            voice: Lead::Kantele,
            shift: 0,
            groove: &ICE_TOMS,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "Bm | Bm | G | A | Bm | E | G A | Bm",
            lead: "^b4:4 ~f#5:4 | e5:3 d5:1 c#5:4 | d5:4 ~g5:4 | f#5:3 e5:1 c#5:4 |
                   ^b4:4 ~f#5:4 | g#5:6 f#5:2 | g5:3 f#5:1 e5:2 c#5:2 | ~b4:6 a#4:2",
            counter: "d5:8 | f#5:8 | g5:8 | e5:8 | d5:8 | e5:8 | d5:4 e5:4 | f#5:8",
            groove: &AURORA_FULL,
            crash: true,
            ..PLAIN
        },
    ],
};

static STROLL: Groove = Groove {
    kick: "X.......X.......",
    snare: "....x.......x...",
    ride: "X...x.x.X...x.x.",
    tamb: "....x.......x...",
    strum: "....D.......D.u.",
    bass: "R---5--a",
    comp: Comp::Hold,
    ..SILENT
};
static STROLL_SWEET: Groove = Groove {
    kick: "X.......X.......",
    snare: "....x.......x...",
    hat: "x.x.x.x.x.x.x.x.",
    tamb: "....x.......x...",
    strum: "D...D.u.D...D.u.",
    bass: "R-3-5-3a",
    arp: "02435342",
    comp: Comp::Hold,
    ..SILENT
};

static RESULTS: Song = Song {
    bpm: 122.0,
    bar: 8,
    swing: 0.33,
    key: (7, false),
    tremolo: (0.30, 5.6),
    echo: (0.667, 0.26),
    trim: 0.89,
    loop_section: 1,
    sections: &[
        Section {
            chords: "G | Em | Am | D7",
            lead: "-:8 | -:8 | -:8 | -:2 a4:2 f#4:2 d4:2",
            groove: &STROLL,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "G | Em | C | D7 | G | B7 | Am D7 | G",
            lead: "^g4:3 d5:3 c5:2 | b4:3 a4:1 g4:4 | c5:3 ~g5:3 e5:2 | f#5:3 e5:1 d5:4 |
                   ^g4:3 d5:3 c5:2 | d#5:3 e5:1 ~f#5:4 | e5:2 c5:2 a4:2 f#4:2 | ~g4:6 -:2",
            groove: &STROLL,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "C | Cm | G | E7 | Am | A7 | D7 | D7",
            lead: "e5:4 ~g5:4 | eb5:4 g5:4 | d5:6 b4:2 | g#4:2 b4:2 d5:4 |
                   c5:3 d5:1 ~e5:4 | c#5:3 d5:1 e5:2 g5:2 | ~f#5:4 a5:4 | c5:2 a4:2 f#4:4",
            voice: Lead::Accordion,
            shift: 0,
            groove: &STROLL_SWEET,
            fill: true,
            ..PLAIN
        },
        Section {
            chords: "G | Em | C | D7 | G | B7 | Am D7 | G",
            lead: "^g4:3 d5:3 c5:2 | b4:3 a4:1 g4:4 | c5:3 ~g5:3 e5:2 | f#5:3 e5:1 d5:4 |
                   ^g4:3 d5:3 c5:2 | d#5:3 e5:1 ~f#5:4 | e5:2 c5:2 a4:2 f#4:2 | ~g4:8",
            counter: "-:8 | g5:8 | e5:8 | a5:8 | -:4 b4:4 | a4:8 | c5:4 a4:4 | b4:8",
            groove: &STROLL_SWEET,
            crash: true,
            ..PLAIN
        },
        Section {
            chords: "Em | C | Am | D7",
            lead: "-:2 b4:2 e5:2 g5:2 | ~e5:6 c5:2 | -:2 a4:2 c5:2 e5:2 | d5:4 c5:2 a4:2",
            groove: &STROLL,
            fill: true,
            ..PLAIN
        },
    ],
};

pub(crate) fn song(track: Track) -> &'static Song {
    match track {
        Track::Title => &TITLE,
        Track::Kauppatori => &KAUPPATORI,
        Track::Seurasaari => &SEURASAARI,
        Track::Suomenlinna => &SUOMENLINNA,
        Track::Harmaja => &HARMAJA,
        Track::Results => &RESULTS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::{EIGHTH, chord, compile, melody};

    #[test]
    fn music_is_well_formed() {
        for track in Track::ALL {
            let song = song(track);
            let bar = song.bar * EIGHTH;
            for (i, s) in song.sections.iter().enumerate() {
                let bars = s.chords.split('|').count();
                for name in s.chords.split(['|', ' ', '\n']).filter(|n| !n.is_empty()) {
                    assert!(chord(name).is_some(), "{track:?} {i}: chord {name}");
                }
                for text in [s.lead, s.counter] {
                    if text.is_empty() {
                        continue;
                    }
                    assert_eq!(text.split('|').count(), bars, "{track:?} {i}: bars");
                    for (b, cell) in text.split('|').enumerate() {
                        assert_eq!(melody(cell).1, bar, "{track:?} {i} bar {b}: {cell}");
                    }
                }
                let g = s.groove;
                for (p, per_bar) in [
                    (g.kick, 2),
                    (g.snare, 2),
                    (g.hat, 2),
                    (g.ride, 2),
                    (g.tom, 2),
                    (g.tamb, 2),
                    (g.strum, 2),
                    (g.bass, 1),
                    (g.arp, 1),
                ] {
                    assert!(p.len().is_multiple_of((song.bar * per_bar) as usize), "{track:?} {i}: {p}");
                }
            }
            let score = compile(song);
            let seconds = (score.end - score.loop_start) as f32 / 48.0 * 60.0 / song.bpm;
            assert!((45.0..90.0).contains(&seconds), "{track:?}: {seconds} s");
        }
    }

    #[test]
    fn tunes_fit_their_chords() {
        for track in Track::ALL {
            let song = song(track);
            let bar = song.bar * EIGHTH;
            for (i, s) in song.sections.iter().enumerate() {
                let cells: Vec<Vec<&str>> =
                    s.chords.split('|').map(|c| c.split_whitespace().collect()).collect();
                for text in [s.lead, s.counter] {
                    for n in melody(text).0.iter().filter(|n| n.length >= 4 * EIGHTH) {
                        let names = &cells[(n.start / bar) as usize];
                        let part = (n.start % bar) as usize * names.len() / bar as usize;
                        let c = chord(names[part]).unwrap();
                        let clash = c.tones.iter().any(|t| (n.pitch - t).rem_euclid(12) == 1);
                        let member = c.tones.contains(&(n.pitch.rem_euclid(12)));
                        assert!(member || !clash, "{track:?} {i}: {n:?} on {}", names[part]);
                    }
                }
            }
        }
    }
}
