module Pet exposing (Hunger(..), Model(..), Msg(..), Speech(..), init, update)


type Hunger
    = Full
    | Peckish
    | Starving


type Speech
    = Quiet
    | Thinking


type Model
    = Egg
    | Alive Hunger Speech
    | Gone


type Msg
    = Tick
    | Feed
    | Talk
    | Reply


init : Model
init =
    Egg


update : Msg -> Model -> Model
update msg state =
    case msg of
        Tick ->
            case state of
                Egg ->
                    Alive Full Quiet

                Alive Full speech ->
                    Alive Peckish speech

                Alive Peckish speech ->
                    Alive Starving speech

                Alive Starving _ ->
                    Gone

                Gone ->
                    Gone

        Feed ->
            case state of
                Alive _ speech ->
                    Alive Full speech

                Egg ->
                    Egg

                Gone ->
                    Gone

        Talk ->
            case state of
                Alive hunger Quiet ->
                    Alive hunger Thinking

                Alive hunger Thinking ->
                    Alive hunger Thinking

                Egg ->
                    Egg

                Gone ->
                    Gone

        Reply ->
            case state of
                Alive hunger Thinking ->
                    Alive hunger Quiet

                Alive hunger Quiet ->
                    Alive hunger Quiet

                Egg ->
                    Egg

                Gone ->
                    Gone
