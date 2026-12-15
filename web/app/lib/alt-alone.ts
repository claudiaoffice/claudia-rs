// A lone Alt, pressed and let go with nothing in between, moves the focus to the menu bar (panel D: "Reach the bar").
// Alt is also held to turn snapping off while an object is moved or turned (`lib/turning.ts`,
// `lib/object-interaction.ts`): the pointer pressed, moved or the wheel turned while it is down make it no longer
// alone, so letting go of it after such a drag leaves the focus where it was (UX-139). A held key repeats its keydown;
// a repeat does not make Alt alone again.

export class AltAlone {
  private alone = false

  /** A key went down anywhere on the page. */
  keydown(event: Pick<KeyboardEvent, 'key' | 'repeat'>): void {
    if (event.key === 'Alt' && event.repeat) return
    this.alone = event.key === 'Alt'
  }

  /** The pointer was pressed, dragged or the wheel turned: whatever Alt was held for, it was not the menu bar. */
  other(): void {
    this.alone = false
  }

  /** A key came up: whether it was a lone Alt, which goes to the menu bar. */
  keyup(event: Pick<KeyboardEvent, 'key'>): boolean {
    const reach = event.key === 'Alt' && this.alone
    this.alone = false
    return reach
  }
}
