<?php

declare(strict_types=1);

/** @deprecated */
final class Legacy
{
    public static int $count = 0;
    public const LIMIT = 1;

    public static function make(): void
    {
        self::$count = self::LIMIT;
        Legacy::$count++;
    }
}

function uses(): void
{
    // @mago-expect analysis:deprecated-class
    echo Legacy::$count;
    // @mago-expect analysis:deprecated-class
    Legacy::$count = 2;
    // @mago-expect analysis:deprecated-class
    Legacy::make();
    // @mago-expect analysis:deprecated-class
    echo Legacy::LIMIT;
    echo Legacy::class;
}

/** @deprecated */
function also_deprecated(): void
{
    Legacy::make();
}
