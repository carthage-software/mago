<?php

/** @template I of bool */
final class ConditionalPropertyBox
{
    /** @var (I is true ? null : string) */
    public ?string $p = null;

    /**
     * @param I $i
     * @param (I is true ? null : string) $s
     */
    public function __construct(
        public bool $i,
        public ?string $s,
    ) {}

    public function length(): int
    {
        /** @mago-expect analysis:possibly-null-argument */
        return strlen($this->p);
    }
}

/**
 * @param ConditionalPropertyBox<false> $f
 * @param ConditionalPropertyBox<true> $t
 *
 * @return list{string, null, string, null}
 */
function conditional_property_type_of_generic_instance(ConditionalPropertyBox $f, ConditionalPropertyBox $t): array
{
    return [$f->p, $t->p, $f->s, $t->s];
}
