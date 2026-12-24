<?php

declare(strict_types=1);

final class PropertyBoundByReferenceForeach
{
    private int $last = 0;

    /**
     * @param list<int> $items
     */
    public function bind(array &$items): void
    {
        foreach ($items as &$item) {
            $this->last = &$item;
        }
    }
}

final class PropertyBoundByReferenceStatic
{
    /**
     * @var array<string, int>
     */
    private static array $cache = [];

    /**
     * @param array<string, int> $target
     */
    public static function bind(array &$target): void
    {
        self::$cache = &$target;
    }
}

final class PropertyWrittenByValue
{
    // @mago-expect analysis:write-only-property
    private int $value = 0;

    public function set(int $value): void
    {
        $this->value = $value;
    }
}
