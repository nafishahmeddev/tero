# Brand colour study

Updated 2026-12-17. Image: [brand-colors.png](brand-colors.png) (gallery page
"Brand colour study"). Code: `crates/tero-ui/src/theme/brand.rs`; the app wears
`brand::ACTIVE`, and every accent role (buttons, focus ring, selection, switch,
links, selected cards, terminal cursor and selection, the logo) comes from it.

## Method

Each ramp is built in OKLab from the candidate's seed: fixed lightness steps
(0.97 to 0.29) for 50 to 900, chroma scaled per step and pulled into the sRGB
gamut. Night uses step 400 as the accent, hover 300, pressed 500. Day uses
600, hover 700, pressed 800. Button text is white or ink (#141624), whichever
has the higher WCAG contrast.

## Contrast (WCAG 2.x ratio)

Night bg #0B1023, Day bg #EAEFF0. 4.5 passes AA for body text, 3.0 for large
text and UI parts.

| Candidate | Night accent (400) | on Night bg | Button text | Day accent (600) | on Day bg | on white card | Button text |
|---|---|---|---|---|---|---|---|
| Cobalt | #5C9AFF | 6.76 | ink 6.43 | #3168D1 | 4.49 | 5.21 | white 5.21 |
| Jade | #36B69C | 7.49 | ink 7.12 | #00836C | 4.06 | 4.71 | white 4.71 |
| Teal | #37B1BE | 7.37 | ink 7.00 | #007F8B | 4.11 | 4.76 | white 4.76 |
| Indigo | #7893FF | 6.67 | ink 6.34 | #495AE7 | 4.64 | 5.39 | white 5.39 |
| Sapphire | #5F99FF | 6.73 | ink 6.40 | #2863E3 | 4.54 | 5.27 | white 5.27 |
| Amber | #D09100 | 6.95 | ink 6.61 | #9A6200 | 4.39 | 5.10 | white 5.10 |
| Coral | #FD6948 | 6.55 | ink 6.23 | #C03817 | 4.74 | 5.50 | white 5.50 |

## Ramps

| Candidate | 50 | 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 | 900 |
|---|---|---|---|---|---|---|---|---|---|---|
| Cobalt | #E5F6FF | #CDE9FF | #A9D2FF | #85B6FF | #5C9AFF | #4480F2 | #3168D1 | #2252AD | #173D87 | #0A275F |
| Jade | #E2FCF4 | #C4F4E7 | #96E3CF | #65CDB5 | #36B69C | #009C84 | #00836C | #006956 | #005041 | #00362A |
| Teal | #E2FBFE | #C4F2F7 | #96DFE8 | #65C9D5 | #37B1BE | #0698A5 | #007F8B | #006670 | #004D56 | #00333A |
| Indigo | #E8F4FF | #D6E6FF | #B9CDFF | #98B1FF | #7893FF | #5C72FF | #495AE7 | #3845BF | #293296 | #191E6A |
| Sapphire | #E2F6FF | #CEE9FF | #ADD1FF | #86B6FF | #5F99FF | #3B7BFF | #2863E3 | #1A4DBC | #103993 | #052368 |
| Amber | #FFF3D8 | #FFE4B3 | #F6CA7C | #E5AD3D | #D09100 | #B57900 | #9A6200 | #7D4C00 | #603900 | #422400 |
| Coral | #FFEEE6 | #FFDCD1 | #FFBCA9 | #FF9378 | #FD6948 | #E04E2D | #C03817 | #9D2608 | #7A1901 | #550A00 |

## Notes per candidate

- Cobalt: the current blue, kept only for comparison.
- Jade: calm and premium, but close to the success green, so "connected"
  dots and the brand would blur.
- Teal: technical and cool; sits close to the info cyan.
- Indigo: denser and more serious than cobalt without turning violet; no
  clash with any status colour. Recommended.
- Sapphire: the safe professional blue, but close to the cobalt that was
  rejected.
- Amber: warm and premium, but it is the warning colour's family.
- Coral: energetic and distinctive, but it is the danger colour's family.
