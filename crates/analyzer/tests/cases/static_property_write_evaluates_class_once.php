<?php

declare(strict_types=1);

final class StaticWriteStore
{
    /** @var list<int> */
    public static array $items = [];
}

/** @param 1 $value */
function static_write_takes_one(int $value): void {}

/** @param list<class-string<StaticWriteStore>> $classes */
function static_property_write_evaluates_class_once(array $classes): void
{
    $append = 0;
    $classes[$append++]::$items[] = 3;
    static_write_takes_one($append);

    $offset = 0;
    $classes[$offset++]::$items[0] = 3;
    static_write_takes_one($offset);

    $push = 0;
    array_push($classes[$push++]::$items, 3);
    static_write_takes_one($push);

    $sort = 0;
    sort($classes[$sort++]::$items);
    static_write_takes_one($sort);
}
