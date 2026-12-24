<?php

declare(strict_types=1);

final class MissingStaticPropertyCounter
{
    public static int $count = 1;

    public static function isSet(): bool
    {
        // @mago-expect analysis:non-existent-property
        return isset(self::$missing);
    }
}

final class MissingStaticPropertyEmpty
{
}

/** @param class-string<MissingStaticPropertyCounter>|class-string<MissingStaticPropertyEmpty> $class */
function missing_static_property_count(string $class): int
{
    // @mago-expect analysis:non-existent-property
    return $class::$count;
}
