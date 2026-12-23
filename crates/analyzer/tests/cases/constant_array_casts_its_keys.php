<?php

declare(strict_types=1);

final class ConstantArrayCastsKeys
{
    public const BOOLS = [true => 'a', false => 'b', 'c'];
}

/**
 * @return array{0: string, 1: string, 2: string}
 */
function constant_array_casts_its_keys(): array
{
    return ConstantArrayCastsKeys::BOOLS;
}
