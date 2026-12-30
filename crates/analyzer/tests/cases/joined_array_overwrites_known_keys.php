<?php

declare(strict_types=1);

namespace JoinedArrayOverwritesKnownKeys;

interface Service {}

final class Mailer implements Service {}

final class Other {}

/**
 * @param array<class-string, int> $classes
 * @param array<class-string<Service>, int> $services
 */
function class_names(array $classes, array $services): void
{
    \Mago\confirm(
        array_merge([Mailer::class => 'x'], $classes),
        "array{'JoinedArrayOverwritesKnownKeys\Mailer': int|string('x'), ...<class-string, int>}",
    );
    \Mago\confirm(
        array_replace([Mailer::class => 'x'], $classes),
        "array{'JoinedArrayOverwritesKnownKeys\Mailer': int|string('x'), ...<class-string, int>}",
    );
    \Mago\confirm(
        $services + [Mailer::class => 'x', Other::class => 'y'],
        "array{'JoinedArrayOverwritesKnownKeys\Mailer': int|string('x'), 'JoinedArrayOverwritesKnownKeys\Other': string('y'), ...<class-string<JoinedArrayOverwritesKnownKeys\Service>, int>}",
    );
}

/**
 * @template K of array-key
 *
 * @param array<K, int> $keyed
 *
 * @return array{a: int|string, 5: int|string, ...}
 */
function template_keys(array $keyed): array
{
    $sum = $keyed + ['a' => 'x', 5 => 'y'];
    \Mago\confirm($sum['a'], "int|string('x')");
    \Mago\confirm($sum[5], "int|string('y')");

    $replaced = array_replace(['a' => 'x', 5 => 'y'], $keyed);
    \Mago\confirm($replaced['a'], "int|string('x')");
    \Mago\confirm($replaced[5], "int|string('y')");

    return $sum;
}

/**
 * @param array<'b', int> $literal
 * @param array<int<5, 9>, int> $range
 */
function narrow_keys(array $literal, array $range): void
{
    \Mago\confirm($literal + ['a' => 'x', 'b' => 'y'], "array{'a': string('x'), 'b': int|string('y'), ...<string('b'), int>}");
    \Mago\confirm($range + [1 => 'x', 5 => 'y'], "array{1: string('x'), 5: int|string('y'), ...<int<5, 9>, int>}");
}
