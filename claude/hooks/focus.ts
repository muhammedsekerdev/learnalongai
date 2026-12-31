// Lets go of a pressed button. The app gives the focus back to it on every
// redraw, it redraws on every scroll, and the wheel sticks for as long as it
// does. A button that comes back under another key loses the focus to the
// panel itself, as a click beside the buttons does.
import type { RenderElement } from 'claude-code'

const MARK = '~'

/** What to draw under the other key after a press; null when that is the panel's own. */
export const letGo = (pressed: string) => (pressed.endsWith(MARK) ? null : pressed)

/** The drawing with that one button under its other key. */
export const rekey = (drawn: RenderElement, released: string | null): RenderElement => {
  if (released === null) return drawn
  const change = <T,>(node: T): T => {
    if (Array.isArray(node)) return node.map(change) as T
    if (typeof node !== 'object' || node === null || !('type' in node)) return node
    const { type, props, children } = node as { type: unknown; props?: { key?: string }; children?: unknown }
    const isIt = type === 'Button' && props?.key === released
    return { ...node, ...(isIt && { props: { ...props, key: released + MARK } }), ...(children !== undefined && { children: change(children) }) }
  }
  return change(drawn)
}
