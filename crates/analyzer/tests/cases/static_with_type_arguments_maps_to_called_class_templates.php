<?php

declare(strict_types=1);

/**
 * @template K of array-key
 * @template V
 */
class StaticArgumentsCollection
{
    /**
     * @param array<K, V> $items
     */
    final public function __construct(
        public array $items,
    ) {}

    /**
     * @template U
     *
     * @param list<U> $items
     *
     * @return static<int, U>
     */
    public static function make(array $items): static
    {
        return new static($items);
    }

    /**
     * @return static<K, V>
     */
    public function copy(): static
    {
        return $this;
    }
}

/**
 * @template V
 *
 * @extends StaticArgumentsCollection<int, V>
 */
final class StaticArgumentsList extends StaticArgumentsCollection {}

/**
 * @template A
 * @template B of array-key
 *
 * @extends StaticArgumentsCollection<B, A>
 */
final class StaticArgumentsSwapped extends StaticArgumentsCollection {}

/**
 * @param StaticArgumentsList<string> $list
 */
function static_arguments_take_string_list(StaticArgumentsList $list): void
{
    echo count($list->items);
}

/**
 * @param StaticArgumentsSwapped<bool, int> $swapped
 */
function static_arguments_take_swapped(StaticArgumentsSwapped $swapped): void
{
    echo count($swapped->items);
}

/**
 * @param StaticArgumentsList<string> $list
 * @param StaticArgumentsSwapped<bool, int> $swapped
 * @param list<string> $items
 */
function static_with_type_arguments_maps_to_called_class_templates(
    StaticArgumentsList $list,
    StaticArgumentsSwapped $swapped,
    array $items,
): void {
    static_arguments_take_string_list(StaticArgumentsList::make($items));
    static_arguments_take_string_list($list::make($items));
    static_arguments_take_string_list($list->make($items));
    static_arguments_take_swapped($swapped->copy());
}
