<?php

declare(strict_types=1);

class Shape
{
    private const int LABEL = 1;

    public static function label(): int|string
    {
        return is_string(static::LABEL) ? 'named ' . static::LABEL : self::LABEL;
    }
}

final class Square extends Shape
{
    public const string LABEL = 'square';
}
