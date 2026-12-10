import { z } from "zod";

const text = z.string().trim().min(1);
export const architectSpec = z.strictObject({
  summary: text,
  requirements: z.array(text).min(1),
  implementationSteps: z.array(text).min(1),
  acceptanceCriteria: z.array(text).min(1),
});

export type ArchitectSpec = z.infer<typeof architectSpec>;
