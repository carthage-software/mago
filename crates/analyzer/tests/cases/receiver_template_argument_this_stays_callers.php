<?php

declare(strict_types=1);

/** @template T of object */
class ReceiverThisArgumentBox
{
    /** @param T $value */
    public function __construct(
        private mixed $value,
    ) {}

    /** @return T */
    public function get(): mixed
    {
        return $this->value;
    }

    /** @param ReceiverThisArgumentBox<$this> $other */
    public function check(ReceiverThisArgumentBox $other): static
    {
        return $other->get();
    }
}
