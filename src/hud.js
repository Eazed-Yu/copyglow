import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import './style.css'

const pill = document.querySelector('#pill')
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)')
let animation
let timeout

await listen('show-copy', ({ payload: { id, position, durationMs } }) => {
  clearTimeout(timeout)
  const visible = Number(getComputedStyle(pill).opacity) > 0.5
  animation?.cancel()

  const offset = position === 'top' ? -9 : 9
  const motion = !reducedMotion.matches
  const entrance = motion ? [
    visible
      ? { opacity: 1, transform: 'scale(.96)' }
      : { opacity: 0, transform: `translateY(${offset}px) scale(.72, .85)` },
    { opacity: 1, transform: 'translateY(1px) scale(1.025)', offset: .7 },
    { opacity: 1, transform: 'translateY(0) scale(1)' },
  ] : [{ opacity: 1 }, { opacity: 1 }]
  animation = pill.animate(entrance, {
    duration: motion ? 190 : 0,
    easing: 'cubic-bezier(.18,.76,.25,1)',
    fill: 'forwards',
  })

  timeout = setTimeout(() => {
    animation.cancel()
    const exit = pill.animate([
      { opacity: 1, transform: 'translateY(0) scale(1)' },
      { opacity: 0, transform: motion ? `translateY(${offset / 2}px) scale(.96)` : 'none' },
    ], { duration: motion ? 150 : 0, easing: 'ease-in', fill: 'forwards' })
    animation = exit
    exit.onfinish = () => {
      invoke('dismiss_hud', { id }).catch(console.error)
    }
  }, durationMs + (motion ? 190 : 0))
}, { target: 'hud' })

await invoke('hud_ready')
