<?php

declare(strict_types=1);

class SharedStaticPropertyBase
{
    public static ?int $count = null;
}

final class SharedStaticPropertyChild extends SharedStaticPropertyBase
{
    public static function viaSelf(): int
    {
        self::$count = 5;

        return parent::$count;
    }

    public static function viaParent(): int
    {
        parent::$count = 5;

        return self::$count;
    }
}

final class RedeclaredStaticPropertyChild extends SharedStaticPropertyBase
{
    public static ?int $count = null;

    public static function viaSelf(): int
    {
        self::$count = 5;

        // @mago-expect analysis:nullable-return-statement,invalid-return-statement
        return parent::$count;
    }
}
