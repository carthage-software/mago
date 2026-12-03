<?php

class A
{
    public $a {
        &final get {
            return $this->a;
        }
    }
}
