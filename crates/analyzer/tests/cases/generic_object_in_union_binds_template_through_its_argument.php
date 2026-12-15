<?php

declare(strict_types=1);

/** @template T */
final class UnionBindBox
{
    /** @param T $val */
    public function __construct(
        public mixed $val,
    ) {}
}

/**
 * @template T
 * @param UnionBindBox<T>|T $v
 * @return T
 */
function union_bind_unbox(mixed $v): mixed
{
    exit(0);
}

/**
 * @template T
 * @param UnionBindBox<array<T>>|T $v
 * @return T
 */
function union_bind_unbox_array(mixed $v): mixed
{
    exit(0);
}

function union_bind_takes_int(int $x): void
{
    echo $x;
}

/** @param UnionBindBox<int> $box */
function union_bind_from_box(UnionBindBox $box): void
{
    union_bind_takes_int(union_bind_unbox($box));
}

/** @param UnionBindBox<int>|int $v */
function union_bind_from_box_or_int(UnionBindBox|int $v): void
{
    union_bind_takes_int(union_bind_unbox($v));
}

/** @param UnionBindBox<int> $box */
function union_bind_box_the_atom_cannot_take(UnionBindBox $box): UnionBindBox
{
    return union_bind_unbox_array($box);
}
