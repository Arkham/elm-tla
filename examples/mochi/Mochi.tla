---- MODULE Mochi ----
\* Mochi hatches from an egg, ages across three hunger
\* levels, and can talk while its clock keeps ticking.
\* A late reply to a gone pet changes nothing.
VARIABLE state

Hunger == {"Full", "Peckish", "Starving"}
Speech == {"Quiet", "Thinking"}
States ==
    {<<"Egg">>, <<"Gone">>}
        \cup ({"Alive"} \X Hunger \X Speech)

Init ==
    state = <<"Egg">>

Tick ==
    /\ state # <<"Gone">>
    /\ state' =
        IF state = <<"Egg">> THEN
            <<"Alive", "Full", "Quiet">>
        ELSE IF state[2] = "Full" THEN
            <<"Alive", "Peckish", state[3]>>
        ELSE IF state[2] = "Peckish" THEN
            <<"Alive", "Starving", state[3]>>
        ELSE
            <<"Gone">>

Feed ==
    /\ state[1] = "Alive"
    /\ state' = <<"Alive", "Full", state[3]>>

Talk ==
    /\ state[1] = "Alive"
    /\ state[3] = "Quiet"
    /\ state' = <<"Alive", state[2], "Thinking">>

Reply ==
    /\ state[1] = "Alive"
    /\ state[3] = "Thinking"
    /\ state' = <<"Alive", state[2], "Quiet">>

Next == Tick \/ Feed \/ Talk \/ Reply
TypeOK == state \in States
====
