<?php

declare(strict_types=1);

/** @template T */
class Box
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

    /** @return list<static> */
    public function many(): array
    {
        return [$this];
    }

    /**
     * @template U
     *
     * @param U $other
     *
     * @return array{static, U}
     */
    public function pair(mixed $other): array
    {
        return [$this, $other];
    }
}

/** @param Box<int> $box */
function from_list(Box $box): int
{
    $many = $box->many(...);

    return $many()[0]->get();
}

/** @param Box<int> $box */
function from_shape(Box $box): int
{
    $pair = $box->pair(...);

    return $pair('x')[0]->get();
}
