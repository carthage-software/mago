<?php

class A
{
    public $a {
        final &get {
            return $this->a;
        }
    }

    public $b {
        final &get => $this->b;
    }

    public $c {
        #[Hook]
        final &get {
            return $this->c;
        }
    }
}
