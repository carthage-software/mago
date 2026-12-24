<?php

declare(strict_types=1);

/**
 * @param array<string, null> $a
 *
 * @return array<never, never>
 */
function array_filter_of_only_falsy_values(array $a): array
{
    return array_filter($a);
}

/**
 * @template T of array<string, ?int>
 *
 * @param T $a
 *
 * @return array<string, int>
 */
function array_filter_of_a_template(array $a): array
{
    return array_filter($a);
}

/**
 * @template T of array<string, ?int>
 *
 * @param T $a
 *
 * @return array<string, int>
 */
function array_filter_of_a_template_with_callback(array $a): array
{
    return array_filter($a, is_int(...));
}
