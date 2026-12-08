<?php

declare(strict_types=1);

/** @template T */
class Holder
{
    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {}

    /** @return T */
    public function get(): mixed
    {
        return $this->value;
    }
}

/**
 * @template T
 *
 * @extends Holder<list<T>>
 */
final class ListHolder extends Holder {}

/** @return list<int> */
function from_list_holder(): array
{
    $holder = new ListHolder([1, 2]);

    return $holder->get();
}

/** @return ListHolder<string> */
function typed_list_holder(): ListHolder
{
    return new ListHolder(['a']);
}
