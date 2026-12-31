import { download } from '../lib/download'

export type MonthPicture = { title: string; bots: string; numbers: [value: number, label: string][]; name: string }

const SIDE = 1080
const BOX = { width: 444, height: 300, gap: 32, left: 80, top: 320 }

/** Draws the card in the colours it has on screen, and saves it. Nothing leaves the browser. */
export async function saveMonth(card: HTMLElement, picture: MonthPicture): Promise<void> {
  await document.fonts.ready
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = SIDE
  const draw = canvas.getContext('2d')
  if (!draw) throw new Error('this browser draws no picture')
  const style = (selector: string) => getComputedStyle(card.querySelector(selector) ?? card)
  const colours = { card: getComputedStyle(card).backgroundColor, ink: getComputedStyle(card).color, box: style('dl > div').backgroundColor, muted: style('dt').color }
  const font = getComputedStyle(card).fontFamily
  const say = (text: string, x: number, y: number, size: number, colour: string, weight = 400) => {
    draw.font = `${weight} ${size}px ${font}`
    draw.fillStyle = colour
    draw.fillText(text, x, y, BOX.width - 64)
  }
  draw.fillStyle = colours.card
  draw.fillRect(0, 0, SIDE, SIDE)
  say(picture.title, BOX.left, 180, 72, colours.ink, 600)
  say(picture.bots, BOX.left, 240, 36, colours.muted)
  picture.numbers.forEach(([value, label], at) => {
    const x = BOX.left + (at % 2) * (BOX.width + BOX.gap)
    const y = BOX.top + Math.floor(at / 2) * (BOX.height + BOX.gap)
    draw.fillStyle = colours.box
    draw.beginPath()
    draw.roundRect(x, y, BOX.width, BOX.height, 48)
    draw.fill()
    say(String(value), x + 40, y + 150, 96, colours.ink, 600)
    say(label, x + 40, y + 220, 34, colours.muted)
  })
  const file = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'))
  if (!file) throw new Error('the picture was not made')
  download(picture.name, file)
}
