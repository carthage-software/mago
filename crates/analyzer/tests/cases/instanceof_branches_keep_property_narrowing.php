<?php

declare(strict_types=1);

class InstanceofBranchesKeepPropertyNarrowingFoo
{
    public ?string $p = null;
}

interface InstanceofBranchesKeepPropertyNarrowingBar {}

function instanceof_branches_keep_property_narrowing(InstanceofBranchesKeepPropertyNarrowingFoo $a): int
{
    if ($a->p === null) {
        return 0;
    }

    if (!$a instanceof InstanceofBranchesKeepPropertyNarrowingBar) {
        echo 1;
    } else {
        echo 2;
    }

    return strlen($a->p);
}
