<?php

declare(strict_types=1);

final class CloneGivesObjectFoo {}

function clone_gives_object_nullable(?CloneGivesObjectFoo $n): CloneGivesObjectFoo
{
    return clone $n;
}

function clone_gives_object_union(CloneGivesObjectFoo|int $u): CloneGivesObjectFoo
{
    return clone $u;
}

function clone_gives_object_mixed(mixed $m): object
{
    return clone $m;
}
