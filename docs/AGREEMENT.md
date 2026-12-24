# How Themeloom compares two coders

The Agreement tab compares what two coders did with the same texts. This page gives the method, so that you can cite it and check it by hand.

## What counts as one decision

You choose the unit:

| Unit | One decision is | Good for |
|---|---|---|
| Character | each character of the text | close work, where the exact borders of a passage matter |
| Sentence | each sentence | most interviews |
| Paragraph | each paragraph or turn | coding by whole answers |

For one code, each coder has made a yes or no decision about every unit. A sentence or paragraph counts as coded when any part of it carries the code. 

Pictures are compared pixel by pixel, and recordings without a transcript by tenths of a second. Pixels and seconds cannot be added to characters, so these sources have a result of their own under each code and no part in the totals. The screen names them. In a recording with a transcript, the words are compared and codings on the wave are not.

By default only sources that both people have coded are compared. A source that one of them never opened is not a disagreement.

## The four numbers

| | Coder B: yes | Coder B: no |
|---|---|---|
| **Coder A: yes** | both | only A |
| **Coder A: no** | only B | neither |

`n = both + only A + only B + neither`

## Percent agreement

`Po = (both + neither) / n`

It is easy to read and flatters rare codes, because both coders leave most of the text uncoded.

## Cohen's kappa

```
share A = (both + only A) / n
share B = (both + only B) / n
Pe      = share A × share B + (1 − share A) × (1 − share B)
kappa   = (Po − Pe) / (1 − Pe)
```

`Pe` is the agreement that two people would reach by chance if each coded their own share of the text at random. Kappa is 1 for full agreement, 0 for chance, and below 0 for less than chance. When both coders made the same decision everywhere, `1 − Pe` is 0 and kappa is **not defined**. Themeloom says that instead of showing 1 or 0.

## An example to check

Two coders decide about 100 sentences. Both code 20, only A codes 5, only B codes 10, neither codes 65.

- `Po = (20 + 65) / 100 = 0.85`
- share A = 0.25, share B = 0.30
- `Pe = 0.25 × 0.30 + 0.75 × 0.70 = 0.60`
- `kappa = (0.85 − 0.60) / (1 − 0.60) = 0.625`

A unit test holds these numbers.

## All codes together

The first row pools the four numbers of every compared code and calculates from the sums, so long texts and common codes weigh more. Beside it stands the plain mean of the kappas of the codes. The two can differ. Report which one you used.

## What it cannot tell you

There is no agreed limit for a good kappa, and Themeloom does not colour one in. A kappa says how alike two people applied a codebook. It does not say that the codebook or the reading is right. Many reflexive approaches do not use it at all.

Source: Cohen, J. (1960). A coefficient of agreement for nominal scales. *Educational and Psychological Measurement*, 20(1), 37–46.
