<?php

declare(strict_types=1);

class PrivateConstantShape
{
    private const int SIDES = 0;
    private const NAME = 1;
    protected const int SIZE = 1;

    public function sides(): int
    {
        return self::SIDES + self::NAME + self::SIZE;
    }
}

class PrivateConstantSquare extends PrivateConstantShape
{
    public const string SIDES = 'four';
    public const NAME = 'square';
    // @mago-expect analysis:incompatible-constant-type
    public const string SIZE = 'big';
}

final class PrivateConstantTile extends PrivateConstantSquare
{
    public const string SIDES = 'tile';
}
