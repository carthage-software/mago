<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 */
function unpacked_pick(?string $first = null, mixed $value = null): mixed
{
    return $value;
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 */
function unpacked_required(mixed $value): mixed
{
    return $value;
}

/**
 * @param list<string> $strings
 */
function unpacked_list_templates(array $strings): ?string
{
    return unpacked_pick(...$strings) ?? unpacked_required(...$strings);
}
