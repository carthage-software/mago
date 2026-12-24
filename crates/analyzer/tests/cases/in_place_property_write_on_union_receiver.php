<?php

declare(strict_types=1);

final class InPlaceWriteA
{
    /**
     * @var array<int>
     */
    public array $items = [];

    /**
     * @var list<int>
     */
    public static array $shared = [];
}

final class InPlaceWriteB
{
    /**
     * @var array<int|null>
     */
    public array $items = [];

    /**
     * @var list<int|null>
     */
    public static array $shared = [];
}

/**
 * @param class-string<InPlaceWriteA>|class-string<InPlaceWriteB> $class
 */
function in_place_property_write_on_union_receiver(InPlaceWriteA|InPlaceWriteB $node, string $class): void
{
    $node->items[] = 1;
    sort($node->items);
    $class::$shared[] = 1;

    // @mago-expect analysis:invalid-property-assignment-value
    $node->items[] = 'string';

    // @mago-expect analysis:invalid-property-assignment-value
    $class::$shared[] = 'string';
}
