<?php

declare(strict_types=1);

final class PlainFlags {}

enum PlainFlag
{
    case On;
}

/**
 * @mago-expect analysis:invalid-operand(5)
 *
 * @return list<mixed>
 */
function invert_unsupported_types(PlainFlags $object, PlainFlag $flag, array $array, bool $bool): array
{
    return [
        \Mago\confirm(~$object, 'never'),
        \Mago\confirm(~$flag, 'never'),
        \Mago\confirm(~$array, 'never'),
        \Mago\confirm(~$bool, 'never'),
        \Mago\confirm(~null, 'never'),
    ];
}

/** @mago-expect analysis:possibly-invalid-operand(2) */
function invert_types_with_an_unsupported_member(?int $flags, int|PlainFlags $either): int
{
    return ~$flags | ~$either;
}

function invert_supported_types(int $int, float $float, string $string): void
{
    \Mago\confirm(~$int, 'int');
    \Mago\confirm(~$string, 'string');
    \Mago\confirm(~(int) $float, 'int');
}
