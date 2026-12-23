<?php

declare(strict_types=1);

final class ConstantArrayPlus
{
    public const ITEMS = [1, 2, 'k' => 'v'];

    public const SUM = self::ITEMS + ['z' => 3];
}

/**
 * @return array{0: int, 1: int, k: string, z: int}
 */
function constant_array_plus_is_an_array(): array
{
    return ConstantArrayPlus::SUM;
}
