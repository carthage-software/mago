<?php

declare(strict_types=1);

/**
 * @template T
 */
class StaticCallableBox
{
    /**
     * @param T $value
     */
    public function __construct(
        private mixed $value,
    ) {}

    /**
     * @return T
     */
    public function get(): mixed
    {
        return $this->value;
    }
}

/**
 * @template U
 *
 * @extends StaticCallableBox<U>
 */
class StaticCallableListBox extends StaticCallableBox {}

/**
 * @extends StaticCallableListBox<int>
 */
final class StaticCallableIntBox extends StaticCallableListBox
{
    public function total(): int
    {
        $named = StaticCallableBox::get(...);
        $parent = parent::get(...);

        return $named() + $parent();
    }
}
