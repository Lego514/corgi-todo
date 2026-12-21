import { synchronize } from './coach.ts'

// Only the desktop's own credential and the current Windows profile enter the reader.
// Server selection is intentionally unavailable in the portable build.
const {LEETCODE_COACH_KEY, LOCALAPPDATA} = process.env
function send(payload: object, final: boolean) {
  const line = JSON.stringify({final,...payload})
  if (LEETCODE_COACH_KEY && line.includes(LEETCODE_COACH_KEY)) throw new Error('unsafe')
  process.stdout.write(line+'\n')
}
try {
  const result = await synchronize({LEETCODE_COACH_KEY,LOCALAPPDATA},{
    community:true,verifyOnly:process.argv[2]==='--verify',preview: data => send(data,false)
  })
  send(result,true)
} catch {
  process.stdout.write('{"error":"format","final":true}\n')
}
