# UI design system

Every screen and dialog follows these rules, so a player learns the UI once and always
finds the next step in the same place.

## Colours

Colours are named by role, as in shadcn/ui, in `src/board_view/style.rs`. A screen picks a
role and never a colour of its own, so the look changes in one place.

| Role | For |
|---|---|
| `BACKGROUND`, `FOREGROUND` | Panels and dialogs, and the text on them |
| `PRIMARY` | The accent: the main action, usable action icons, badges and awards |
| `SECONDARY` | Actions that stand back |
| `MUTED` | A highlighted row or a chosen option; its foreground is for quiet text |
| `DESTRUCTIVE` | An action that declines or deletes, under the pointer |
| `BORDER`, `RING` | The edge of a panel, and the outline of what is chosen or hovered |

`PRIMARY` is a golden yellow, the one warm colour on the navy panels. There is no second
accent: when everything stands out, nothing does.

## Actions

- Actions sit at the bottom right of a dialog, the main one last.
- The positive action is the main one, and the only button filled with the accent.
- The negative action is grey with little contrast, so it does not compete.
- An action that declines or deletes something, such as Decline or Withdraw, is grey at
  rest and red under the pointer. Cancel, Close, Back and Leave destroy nothing and stay
  grey.
- Equal choices, such as tabs, menu entries and players to steal from, are options: the
  chosen one is outlined in the accent, not filled.

A button takes a role, and the role alone decides its look.

## Control hints

- A control is explained by an icon of the mouse button or key with a short action beside
  it, such as a right click and "Lower count". Never write the control in words.
- Hints sit at the bottom left of the dialog.
- Hints are small and muted. A player looks for them when stuck; they should not be the
  first thing anyone reads.

## Footer

One shared footer places the hints and the actions. A dialog lists them and leaves the
layout to it. A dialog whose only content is a choice between options has no footer.
