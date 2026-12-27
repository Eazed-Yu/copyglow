import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import './style.css'

for (const icon of document.querySelectorAll('[data-icon]')) {
  icon.setAttribute('aria-hidden', 'true')
}

const enabled = document.querySelector('#enabled')
const position = document.querySelector('#position')
const duration = document.querySelector('#duration')
const preview = document.querySelector('#preview')
const status = document.querySelector('#status')
const fields = [enabled, position, duration]
const hero = document.querySelector('.hero')
const isMac = navigator.platform.startsWith('Mac')
if (isMac) preview.querySelector('kbd').textContent = '⌘ ↵'
let state

function render() {
  enabled.checked = state.preferences.enabled
  position.value = state.preferences.position
  duration.value = state.preferences.durationMs
  hero.dataset.position = position.value
  const messages = {
    starting: '正在连接剪贴板…',
    watching: state.preferences.enabled ? '正在监听剪贴板' : '复制提示已暂停',
    wayland: '原生 Wayland 暂不支持复制提示，请使用 X11 会话',
    unavailable: '无法连接剪贴板',
  }
  preview.disabled = state.watcher === 'wayland'
  status.textContent = messages[state.watcher]
  status.dataset.state = state.watcher === 'watching' && state.preferences.enabled ? 'active' : ''
}

function showError(error) {
  status.textContent = String(error)
  status.dataset.state = 'error'
}

async function load() {
  state = await invoke('get_settings')
  render()
}

document.querySelector('.settings').addEventListener('change', async () => {
  fields.forEach(field => { field.disabled = true })
  try {
    state.preferences = await invoke('save_preferences', {
      preferences: {
        enabled: enabled.checked,
        position: position.value,
        durationMs: Number(duration.value),
      },
    })
    render()
  } catch (error) {
    render()
    showError(error)
  } finally {
    fields.forEach(field => { field.disabled = false })
  }
})

preview.addEventListener('click', () => invoke('preview').catch(showError))
document.addEventListener('keydown', event => {
  if (event.key === 'Enter' && (isMac ? event.metaKey : event.ctrlKey)) {
    event.preventDefault()
    if (!event.repeat) preview.click()
  }
})

try {
  await listen('preferences-changed', ({ payload }) => {
    if (!state) return
    state.preferences = payload
    render()
  }, { target: 'settings' })
  await listen('preferences-error', ({ payload }) => showError(payload), { target: 'settings' })
  await listen('watcher-changed', ({ payload }) => {
    if (!state) return
    state.watcher = payload
    render()
  }, { target: 'settings' })
  await load()
  fields.forEach(field => { field.disabled = false })
} catch (error) {
  showError(error)
}
