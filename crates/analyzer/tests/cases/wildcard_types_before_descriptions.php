<?php

declare(strict_types=1);

namespace WildcardTypesBeforeDescriptions;

final class Level
{
    public const LOW = 1;
    public const LOW_ALT = 2;
    public const HIGH = 3;

    /** @return self::* the level in use */
    public static function any(): int
    {
        return self::HIGH;
    }

    /** @return self::LOW *always* the lowest */
    public static function low(): int
    {
        return self::LOW;
    }

    /** @return self::LOW* *never* the highest */
    public static function lows(): int
    {
        return self::LOW_ALT;
    }

    /** @return Level *never* null */
    public static function make(): Level
    {
        return new Level();
    }
}

\Mago\confirm(Level::any(), 'int(1)|int(2)|int(3)');
\Mago\confirm(Level::low(), 'int(1)');
\Mago\confirm(Level::lows(), 'int(1)|int(2)');
\Mago\confirm(Level::make(), 'WildcardTypesBeforeDescriptions\Level');
