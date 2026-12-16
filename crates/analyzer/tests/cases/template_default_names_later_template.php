<?php

declare(strict_types=1);

/**
 * @template S
 * @template T = U
 * @template U = V
 * @template V = string
 */
final class DefaultChain
{
    /** @var S|null */
    public mixed $s = null;

    /** @var U|null */
    public mixed $u = null;

    /** @var V|null */
    public mixed $v = null;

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

function default_takes_string(string $value): void
{
    echo $value;
}

/**
 * @param DefaultChain<int> $chain
 */
function default_chain_reader(DefaultChain $chain): void
{
    default_takes_string($chain->get());
}
