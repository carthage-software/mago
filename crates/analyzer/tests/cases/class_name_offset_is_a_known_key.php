<?php

declare(strict_types=1);

final class ClassNameOffsetKey {}

/**
 * @param array<string, ?string> $values
 */
function class_name_offset_is_a_known_key(array $values): int
{
    if (!isset($values[ClassNameOffsetKey::class])) {
        $values[ClassNameOffsetKey::class] = 'x';
    }

    return strlen($values[ClassNameOffsetKey::class]);
}
