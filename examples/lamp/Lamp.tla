---- MODULE Lamp ----
\* A lamp that toggles between Dark and Lit.
VARIABLE state

Init ==
    state = "Dark"

\* Only enabled while the lamp is Dark.
SwitchOn ==
    /\ state = "Dark"
    /\ state' = "Lit"

\* Only enabled while the lamp is Lit.
SwitchOff ==
    /\ state = "Lit"
    /\ state' = "Dark"

Next ==
    SwitchOn \/ SwitchOff

TypeOK ==
    state \in {"Dark", "Lit"}
====
