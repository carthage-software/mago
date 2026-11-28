<?php

declare(strict_types=1);

interface InstanceofParentShape {}

class InstanceofParentBox implements InstanceofParentShape {}

final class InstanceofParentTagged extends InstanceofParentBox
{
    public function branch(InstanceofParentShape $shape): int
    {
        if ($shape instanceof parent) {
            return 1;
        }

        return $shape instanceof InstanceofParentBox ? 2 : 0;
    }

    public function matched(InstanceofParentShape $shape): int
    {
        return match (true) {
            $shape instanceof parent => 1,
            default => 0,
        };
    }
}
