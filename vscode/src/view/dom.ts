// Makes elements. Every word goes in as text, never as HTML: the code on the
// card is the user's, the questions come from the server.
type Child = Node | string | false | null | undefined
type Props = {
  class?: string
  /** Finds it again after the view is drawn anew: the focus stays where it was. */
  key?: string
  title?: string
  label?: string
  color?: string
  disabled?: boolean
  pressed?: boolean
  expanded?: boolean
  onClick?: () => void
}

export const el = <Tag extends keyof HTMLElementTagNameMap>(tag: Tag, props: Props = {}, ...children: (Child | Child[])[]): HTMLElementTagNameMap[Tag] => {
  const made = document.createElement(tag)
  if (props.class) made.className = props.class
  if (props.key) made.dataset.key = props.key
  if (props.title) made.title = props.title
  if (props.label) made.setAttribute('aria-label', props.label)
  if (props.color) made.style.setProperty('--own', props.color)
  if (props.disabled) made.setAttribute('disabled', '')
  if (props.pressed !== undefined) made.setAttribute('aria-pressed', String(props.pressed))
  if (props.expanded !== undefined) made.setAttribute('aria-expanded', String(props.expanded))
  if (props.onClick) made.addEventListener('click', props.onClick)
  if (made instanceof HTMLButtonElement) made.type = 'button'
  made.append(...children.flat().filter((c): c is Node | string => c !== null && c !== undefined && c !== false))
  return made
}

/** A drawing as a picture of its own: nothing in it can run or reach the page. */
export const picture = (svg: string, size: number, name = '') => {
  const made = new Image(size, size)
  made.src = `data:image/svg+xml,${encodeURIComponent(svg)}`
  made.alt = name
  made.draggable = false
  return made
}

export const bar = (share: number, color: string, isThick = false) => {
  const inside = el('span')
  inside.style.width = `${Math.round(100 * Math.min(1, share))}%`
  return el('span', { class: isThick ? 'bar thick' : 'bar', color }, inside)
}
