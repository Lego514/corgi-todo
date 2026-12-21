import { createCipheriv, createDecipheriv, hkdfSync, randomBytes } from 'node:crypto'
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

// 每次寫入使用新的 salt 與 IV。金鑰只在此 Node 程序內，磁碟上只有加密後的同步資料。
// 換金鑰或伺服器後舊資料無法通過驗證，先丟棄，絕不重用舊游標。
export function openCache(directory: string, base: string, secret: string) {
  const file = join(directory, 'coach-v2.bin')
  const derive = (salt: Buffer) => Buffer.from(hkdfSync('sha256', secret, salt, 'CorgiTodo:v2:' + base, 32))
  function clear() { rmSync(file, {force:true}) }
  function read() {
    let bytes: Buffer
    try { bytes = readFileSync(file) }
    catch (err) {
      if ((err as NodeJS.ErrnoException).code === 'ENOENT') return
      throw err
    }
    try {
      const cipher = createDecipheriv('aes-256-gcm', derive(bytes.subarray(0,16)), bytes.subarray(16,28))
      cipher.setAuthTag(bytes.subarray(28,44))
      return JSON.parse(Buffer.concat([cipher.update(bytes.subarray(44)),cipher.final()]).toString())
    } catch { clear() }
  }
  function write(state: unknown) {
    const data = JSON.stringify(state)
    if (data.includes(secret)) throw new Error('unsafe')
    const salt = randomBytes(16), iv = randomBytes(12)
    const cipher = createCipheriv('aes-256-gcm', derive(salt), iv)
    const bytes = Buffer.concat([cipher.update(data), cipher.final()])
    mkdirSync(directory, {recursive:true})
    const tmp = file + '.' + randomBytes(8).toString('hex') + '.tmp'
    try {
      // 整頁資料與對應游標一次原子替換。寫入中斷時仍能從上一個完整頁面恢復。
      writeFileSync(tmp, Buffer.concat([salt,iv,cipher.getAuthTag(),bytes]), {flag:'wx',mode:0o600,flush:true})
      renameSync(tmp, file)
    } finally { rmSync(tmp, {force:true}) }
  }
  return {read,write,clear}
}
