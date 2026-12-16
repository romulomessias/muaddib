import { randomUUID } from "node:crypto"
import { link, mkdir, rename, rm, writeFile } from "node:fs/promises"
import { dirname } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { z } from "zod"

export const featureIdSchema = z
  .string()
  .regex(/^[a-z0-9]+(?:-[a-z0-9]+)*$/, "Invalid feature ID.")

export async function createSessionFile(path: string, value: unknown) {
  await mkdir(dirname(path), { recursive: true })
  await saveSessionFile(path, value, link)
}

export async function updateSessionFile<T>(
  path: string,
  update: () => Promise<T>,
) {
  const lock = new DatabaseSync(path + ".lock.sqlite")
  try {
    try {
      lock.exec("PRAGMA busy_timeout = 0; BEGIN IMMEDIATE")
    } catch (error) {
      if (error instanceof Error && "errcode" in error && error.errcode === 5) {
        throw new Error("Session is being updated. Try again.", {
          cause: error,
        })
      }
      throw error
    }
    const next = await update()
    await saveSessionFile(path, next, rename)
    return next
  } finally {
    lock.close()
  }
}

async function saveSessionFile(
  path: string,
  value: unknown,
  publish: (temp: string, path: string) => Promise<void>,
) {
  const temp = path + `.${randomUUID()}.tmp`
  try {
    await writeFile(temp, JSON.stringify(value, null, 2) + "\n", { flag: "wx" })
    await publish(temp, path)
  } finally {
    await rm(temp, { force: true })
  }
}
