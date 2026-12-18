// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Group, Progress, Text } from "@mantine/core";
import { STRENGTH_COLORS, STRENGTH_LABELS, type StrengthScore } from "./passwordStrength";

/** Five segments, filled up to the score, and its name. */
export function StrengthMeter({ score }: { score: StrengthScore }) {
  const color = STRENGTH_COLORS[score];
  return (
    <Group gap="sm" wrap="nowrap" aria-label={`Password strength: ${STRENGTH_LABELS[score]}`} role="img">
      <Group gap={4} wrap="nowrap" w="10rem" aria-hidden>
        {[0, 1, 2, 3, 4].map((i) => (
          <Progress key={i} value={i <= score ? 100 : 0} color={color} size="sm" style={{ flex: 1 }} />
        ))}
      </Group>
      <Text size="sm" c={color} fw={500} aria-hidden>
        {STRENGTH_LABELS[score]}
      </Text>
    </Group>
  );
}
