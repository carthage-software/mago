<?php

declare(strict_types=1);

/**
 * @param array<array-key, array<string, mixed>|mixed> $a
 *
 * @return array<array-key, array<string, mixed>>
 */
function issue_3075(array $a): array
{
    $out = [];
    foreach ($a as $k => $meta) {
        if (!is_array($meta)) {
            continue;
        }

        $out[$k] = $meta;
    }

    return $out;
}

/**
 * @param mixed|false $value
 */
function issue_3075_mixed_part(mixed $value): int
{
    return is_array($value) ? count($value) : 0;
}
