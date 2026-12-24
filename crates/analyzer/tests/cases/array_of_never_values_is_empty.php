<?php

declare(strict_types=1);

/**
 * @param array<'from', never> $a
 *
 * @return array{from?: bool}
 */
function never_values_to_optional_shape(array $a): array
{
    return $a;
}

/**
 * @param array<0, never> $a
 *
 * @return list<bool>
 */
function never_values_to_list(array $a): array
{
    return $a;
}

/**
 * @param array<0, never> $a
 *
 * @return array<string, bool>
 */
function never_values_to_array_of_other_keys(array $a): array
{
    return $a;
}

/**
 * @param array<'from', never> $a
 *
 * @return array{from: bool}
 */
function never_values_to_required_shape(array $a): array
{
    // @mago-expect analysis:invalid-return-statement
    return $a;
}
