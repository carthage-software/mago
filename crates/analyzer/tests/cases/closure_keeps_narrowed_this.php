<?php

declare(strict_types=1);

interface ClosureNarrowedThisNamed
{
    public function name(): string;
}

class ClosureNarrowedThisItem
{
    public function describe(): string
    {
        if ($this instanceof ClosureNarrowedThisNamed) {
            $arrow = fn(): string => $this->name();
            $closure = function (): string {
                return $this->name();
            };

            return $arrow() . $closure();
        }

        return '';
    }
}
