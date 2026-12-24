<?php

class ReturningBranchRefA
{
    /**
     * @var int
     */
    private $foo;

    public function __construct(int &$foo)
    {
        $this->foo = &$foo;
    }
}

class ReturningBranchRefB
{
    /**
     * @var string
     */
    private $bar;

    public function __construct(string &$bar)
    {
        $this->bar = &$bar;
    }
}


function returning_branch_constraint_is_dropped(bool $condition): void
{
    if ($condition) {
        $value = 5;
        new ReturningBranchRefA($value);

        return;
    } else {
        $value = 'b';
        new ReturningBranchRefB($value);
    }

    $value = 'c';
    echo $value;
}

function returning_else_constraint_does_not_conflict(bool $condition): void
{
    if ($condition) {
        $value = 5;
        new ReturningBranchRefA($value);
    } else {
        $value = 'b';
        new ReturningBranchRefB($value);

        return;
    }

    $value = 6;
    echo $value;
}
