<?php

declare(strict_types=1);

/**
 * @param list<string> $strings
 * @param list<int> $ints
 * @param list<float> $floats
 *
 * @return list<float>
 */
function third_of_three(array $strings, array $ints, array $floats): array
{
    return array_map(fn(string $a, int $b, float $c): float => $c + $b + strlen($a), $strings, $ints, $floats);
}

/**
 * @param list<string> $strings
 * @param list<int> $ints
 * @param list<float> $floats
 *
 * @return list<int>
 */
function untyped_second_of_three(array $strings, array $ints, array $floats): array
{
    return array_map(fn($a, $b, $c) => $b, $strings, $ints, $floats);
}

/** @return non-empty-list<float> */
function third_after_mixed(mixed $mixed): array
{
    return array_map(fn($a, $b, $c) => $c, ['s'], $mixed, [1.5]); // @mago-expect analysis:mixed-argument
}

/**
 * @param list<string> $strings
 * @param list<int> $ints
 * @param list<float> $floats
 */
function wrong_third(array $strings, array $ints, array $floats): void
{
    // @mago-expect analysis:invalid-argument
    array_map(static function (string $a, int $b, string $c): void { echo $a, $b, $c; }, $strings, $ints, $floats);
}
