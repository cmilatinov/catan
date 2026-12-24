# UI design system

Every screen and dialog follows these rules, so a player learns the UI once and always
finds the next step in the same place.

## Colors

Colors are named by role, as in shadcn/ui, in `src/board_view/style.rs`. A screen picks a
role and never a color of its own, so the look changes in one place.

| Role | For |
|---|---|
| `BACKGROUND`, `FOREGROUND` | Panels and dialogs, and the text on them |
| `PRIMARY` | The accent: the main action, usable action icons, badges, awards and your own name in an online game |
| `SECONDARY` | Actions that stand back |
| `MUTED` | A highlighted row or a chosen option; its foreground is for quiet text |
| `DESTRUCTIVE` | An action that declines or deletes, under the pointer |
| `CHART_BAR`, `CHART_EXPECTED` | A bar of a chart, and the bar behind it for the count to expect. The one bar that matters now takes `PRIMARY` |
| `BORDER`, `RING` | The edge of a panel, and the outline of what is chosen or hovered |

`PRIMARY` is a golden yellow, the one warm color on the navy panels. There is no second
accent: when everything stands out, nothing does.

## Text

A text style in `src/board_view/style.rs` carries its size, color and font, and a screen picks
a style, never a font. Body text, captions, hints and typed text are Regular. Names, labels and
buttons are Medium. Only titles and the counts on badges are Bold: when every line is bold,
nothing is a title. A box that fits its text measures the text and never guesses.

Names show whole everywhere, however long. Text that does not fit its box shrinks a little, and
then goes over more lines where the box is high enough. The box around a long name gets the
height for that.

Two parts of a line are joined by a comma or a colon, or the second goes in parentheses. Never
join them with a middle dot or a dash.

## Actions

- Actions sit at the bottom right of a dialog, the main one last.
- The positive action is the main one, and the only button filled with the accent.
- The negative action is grey with little contrast, so it does not compete.
- An action that declines or deletes something, such as Decline or Withdraw, is grey at
  rest and red under the pointer. Cancel, Close, Back and Leave destroy nothing and stay
  grey.
- Equal choices, such as tabs, menu entries and players to steal from, are options: the
  chosen one is outlined in the accent, not filled.

- A choice keeps its place while the dialog is open. When something changes, such as a player
  accepting a trade, its look and the note below it change and nothing moves, so a click never
  lands on another choice than the one meant.

A button takes a role, and the role alone decides its look.

A menu entry that cannot be used now is greyed out, with a note under it that says how to get it.
A menu entry that failed says why in the same place.

A step that only asks for cards from the player's hand opens no dialog: they click the cards
in the hand, and the button at the bottom right of the screen submits them. It takes no click
until the pick is complete, and the prompt line above it says what is asked.

## The hand

- Development cards are a group of their own on the left, with a gap to the resources that
  stays open however full the hand is.
- The player drags a card along the hand to arrange its group. The other cards slide apart
  where it lands. This works at any time, also in a dialog and on another player's turn.
- The order is the player's own, on this screen only. A gained card joins its kind, or the
  right end of its group when it is the first of its kind. A card that stays keeps its place.
- The sort button, beside the phase button, puts the cards of a kind together, in the same
  order every time.
- A development card let go over the table is played. Every other card let go there returns
  to the hand.
- A press let go where it was made is a click, which picks a card for a step that asks for
  cards.
- Every screen and dialog that shows a hand shows it in this order.

## Cards

A card is drawn the same everywhere: rounded, with a cream frame that its art lies in and a thin
border on the edge of that frame. The border follows the card at any tilt.

## Control hints

- A control is explained by an icon of the mouse button or key with a short action beside
  it, such as a right click and "Lower count". Never write the control in words. A drag is the
  mouse button with an arrow on either side of the mouse. Those arrows are wide enough to read as
  arrows at the size of a hint.
- A button that is only an icon has a tooltip with its name and what it does.
- Hints sit at the bottom left of the dialog. A step on the play screen itself, such as the
  discard on a 7, has them in a small box at the bottom left of the screen, with the hints to
  move and to rotate the view. Outside a discard the hint to arrange the hand joins them
  whenever a hand with cards to arrange is on the screen.
- Hints are small and muted. A player looks for them when stuck; they should not be the
  first thing anyone reads.

## Before a game

The map on the table behind the setup and the lobby is the one the game starts on, for every
player in the lobby, so a map nobody likes is changed before the game and not regretted after.
Only the host of an online game changes it.

The top of the host's lobby says how friends get in: the address they type, or "Invite friends"
for a game with Steam friends. The rest of the lobby is the same for both.

## The game menu

Escape, or Start on a controller, opens a menu over a local or an online game: Resume, Leave game
and Quit Catan. Escape, Start or Resume closes it. The line above the entries says what leaving costs: a local game is lost, a host
ends the game for everyone, and the others wait for a guest until they join again.

- Leave game leads to where the game was opened: the setup, or the main menu for an online game.
- A veil lies over the game and takes every click beside the menu. An online game goes on under it.
  An open dialog stays open and waits. A card held in the hand goes back to its place.
- It also opens over a game paused for a dropped player.
- It closes by itself when the game ends. The win screen and the notes for a lost game have their
  own button, so Escape and Start do nothing there, nor while a game starts.
- Escape in the chat, or with a button chosen by Tab or the controller, only leaves that field or
  button. The next Escape opens or closes the menu. Start always does so at once, also from the
  chat, and what was typed there stays.

## A Steam invite during a game

An invite or Join Game in Steam that comes during a lobby or a game asks "Leave this game and
join" the friend, with a line that says what leaving costs. Stay, Escape, B and Start change
nothing, and only "Leave and join" leaves.

- The question lies over everything, the game menu included, under the same veil. A lobby, an
  online game or a game that starts goes on behind it.
- With nothing to lose the player joins without a question: before a game, while another join
  waits for its answer, on the win screen and on the note for a lost game. So a player who dropped
  gets back in with Join Game alone.
- When the lobby or the game ends behind the question, the question stays and says that there is
  nothing left to leave.
- With a button chosen by Tab or the controller, the first Escape only leaves that button.
- The newest request counts. One for the lobby the player is in changes nothing.

## Panels that stay open

What a player watches over several turns, such as the chart of the dice rolls, opens and closes
with a click on its button. A tooltip under the pointer is only for a quick look.

## Chat

The chat sits at the bottom left, above the control hints, during play, a pause and on the win
screen. It holds what the players say and a line for every action, so nobody has to watch a turn
to know what happened in it. Rolls and the cards they give have no line: they come every turn and
would bury the rest.

- A line of the log shows a player nothing they could not see at a table: the kind of a stolen
  card only to the thief and the victim, never on a shared screen, and never the kind of a bought
  development card.
- It is open while its field has the keyboard: a click on the field, or a key its empty field
  shows, opens it, and Enter, Escape or a click elsewhere closes it. While it is open the wheel
  scrolls it and leaves the camera alone.
- Its scrollbar shows only while it is open and holds more than fits. Whoever scrolled up stays
  where they read when a line is added.
- Names take their player's color. What players say is brighter than the log.

## Keyboard

Tab and Shift+Tab move through the buttons and fields of a screen, and Enter in a field of a form
does what its main button does.

## Controller

A controller works in the main menu, the local setup, the online forms, the lobby, the game menu,
the question about a Steam invite and the note that ends an online game. During a game it only
opens the game menu.

| Control | Does |
|---|---|
| D-pad, left stick | Moves the selection, again and again while held |
| A | Presses the selected button |
| B | Presses the screen's Back, Cancel or Leave, the game menu's Resume or the invite's Stay. It does nothing on the main menu |
| Start | Opens and closes the game menu during a game, and answers an invite with Stay |

- The selected button has a white outline just outside it, the same one that Tab shows. The
  accent stays the mark of what is chosen.
- The outline appears with the first press on the controller, which only shows it or opens the
  game menu on Resume, and leaves
  with a click of the mouse. A player without a controller never sees it.
- A screen opens on its main action, or on its first button in a menu, in the lobby and in the
  question about an invite. When the selected button is disabled, the selection starts over there.
- Up and down go to the closest button of the next row. Left and right stay in the row. Disabled
  buttons are skipped. Text fields can be selected, and the keyboard types in them.

## Footer

One shared footer places the hints and the actions. A dialog lists them and leaves the
layout to it. A dialog whose only content is a choice between options has no footer.

## Announcements

A thing everyone should notice, such as a played development card, shows large over the
table for about two seconds and then leaves by itself. It comes from where it happened: the
player's own hand, or their row of the scoreboard. A caption above it says who did what, and
says "You" on that player's own screen.

It only shows what already happened, so it takes no clicks, holds nothing up and lies under
every dialog. Several in a row show one after the other, each a little shorter.
