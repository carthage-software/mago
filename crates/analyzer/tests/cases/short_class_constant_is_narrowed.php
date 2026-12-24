<?php

declare(strict_types=1);

final class N
{
    /** @var int|string */
    public const ID = PHP_OS === 'Linux' ? 1 : 'b';

    public static function afterReturn(): string
    {
        if (is_int(N::ID)) {
            return '';
        }

        return N::ID;
    }

    public static function inside(): int
    {
        if (is_int(self::ID)) {
            return self::ID;
        }

        return 1;
    }
}
